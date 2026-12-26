//! JSON values, jq's ordering and equality, arithmetic, and the previews used in messages.
use crate::json::MAX_TREE;
use crate::jstr::JStr;
use crate::num::{self, Lit};
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{self, AtomicUsize};

#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    /// A canonical integer literal. Unlike a computed zero, its zero has no sign.
    Int(i64),
    /// A computed number.
    Num(f64),
    /// Any other literal, kept as written until arithmetic needs a double.
    Lit(Rc<Lit>),
    Str(JStr),
    Arr(Rc<Vec<Value>>),
    Obj(Rc<Obj>),
}

const _: () = assert!(size_of::<Value>() == 16);

/// Members in insertion order. A hash index appears once a wide object is probed repeatedly.
#[derive(Default)]
pub struct Obj {
    items: Vec<(JStr, Value)>,
    probes: Cell<u8>,
    // Boxed to keep the many small objects small.
    #[allow(clippy::box_collection)]
    index: OnceCell<Box<HashMap<JStr, u32>>>,
}

const INDEX_MIN: usize = 24;

impl Clone for Obj {
    fn clone(&self) -> Obj {
        Obj::from_unique(self.items.clone())
    }
}

impl Obj {
    pub fn new() -> Obj {
        Obj::default()
    }
    /// The caller guarantees that no key repeats.
    pub fn from_unique(items: Vec<(JStr, Value)>) -> Obj {
        Obj {
            items,
            ..Obj::default()
        }
    }
    /// A repeated key keeps its first position and its last value.
    pub fn from_decoded(items: Vec<(JStr, Value)>) -> Obj {
        if items.len() <= INDEX_MIN {
            let dup = (1..items.len()).any(|i| {
                let k = &items[i].0;
                items[..i].iter().any(|p| p.0 == *k)
            });
            if !dup {
                return Obj::from_unique(items);
            }
        }
        let mut o = Obj::from_unique(Vec::with_capacity(items.len()));
        for (k, v) in items {
            o.set(k, v);
        }
        o
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter(&self) -> std::slice::Iter<'_, (JStr, Value)> {
        self.items.iter()
    }
    pub fn into_items(self) -> Vec<(JStr, Value)> {
        self.items
    }
    pub fn at(&self, i: usize) -> &(JStr, Value) {
        &self.items[i]
    }
    pub fn at_mut(&mut self, i: usize) -> &mut Value {
        &mut self.items[i].1
    }
    pub fn find(&self, key: &str) -> Option<usize> {
        if self.items.len() > INDEX_MIN {
            if let Some(ix) = self.index.get() {
                return ix.get(key).map(|i| *i as usize);
            }
            let n = self.probes.get();
            if n >= 3 {
                let ix = self.index.get_or_init(|| {
                    let it = self.items.iter().enumerate();
                    Box::new(it.map(|(i, (k, _))| (k.clone(), i as u32)).collect())
                });
                return ix.get(key).map(|i| *i as usize);
            }
            self.probes.set(n + 1);
        }
        self.items.iter().position(|(k, _)| k.as_str() == key)
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.find(key).map(|i| &self.items[i].1)
    }
    pub fn set(&mut self, key: JStr, v: Value) {
        match self.find(&key) {
            Some(i) => self.items[i].1 = v,
            None => self.push_new(key, v),
        }
    }
    /// The caller guarantees that `key` is absent.
    pub fn push_new(&mut self, key: JStr, v: Value) {
        if let Some(ix) = self.index.get_mut() {
            ix.insert(key.clone(), self.items.len() as u32);
        }
        self.items.push((key, v));
    }
    pub fn retain(&mut self, mut keep: impl FnMut(usize) -> bool) {
        let mut i = 0;
        self.items.retain(|_| {
            i += 1;
            keep(i - 1)
        });
        self.index.take();
        self.probes.set(0);
    }
    pub fn sorted(&self) -> Vec<&(JStr, Value)> {
        let mut v: Vec<_> = self.items.iter().collect();
        v.sort_unstable_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        v
    }
}

pub fn take_rc<T: Clone>(rc: Rc<T>) -> T {
    Rc::try_unwrap(rc).unwrap_or_else(|r| (*r).clone())
}

impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Str(JStr::new(s))
    }
}
impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Str(JStr::new(&s))
    }
}

impl Value {
    pub fn arr(v: Vec<Value>) -> Value {
        Value::Arr(Rc::new(v))
    }
    pub fn obj(o: Obj) -> Value {
        Value::Obj(Rc::new(o))
    }
    pub fn len(n: usize) -> Value {
        Value::Int(n as i64)
    }
    /// A literal from strict JSON number text.
    pub fn literal(text: &str) -> Value {
        if let Some(i) = num::canon_int(text.as_bytes()) {
            return Value::Int(i);
        }
        Value::Lit(Rc::new(Lit {
            f: text.parse().unwrap_or(0.0),
            text: text.into(),
        }))
    }
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Null | Value::Bool(false))
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Int(_) | Value::Num(_) | Value::Lit(_) => "number",
            Value::Str(_) => "string",
            Value::Arr(_) => "array",
            Value::Obj(_) => "object",
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Num(f) => Some(*f),
            Value::Lit(l) => Some(l.f),
            _ => None,
        }
    }
    pub fn is_num(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Num(_) | Value::Lit(_))
    }
    fn rank(&self) -> u8 {
        match self {
            Value::Null => 0,
            Value::Bool(false) => 1,
            Value::Bool(true) => 2,
            Value::Int(_) | Value::Num(_) | Value::Lit(_) => 3,
            Value::Str(_) => 4,
            Value::Arr(_) => 5,
            Value::Obj(_) => 6,
        }
    }
    pub fn same_kind(&self, o: &Value) -> bool {
        self.rank() == o.rank()
    }
    /// How many containers nest here; stops just past `limit`. A shared container is measured
    /// once. Also answers the child with the greatest depth.
    fn depth(&self, limit: usize, last: &Last) -> (usize, Option<&Value>) {
        let address = |v: &Value| match v {
            Value::Arr(a) if Rc::strong_count(a) > 1 => Some(Rc::as_ptr(a).cast::<()>()),
            Value::Obj(o) if Rc::strong_count(o) > 1 => Some(Rc::as_ptr(o).cast::<()>()),
            _ => None,
        };
        if !self.is_container() {
            return (0, None);
        }
        let mut deepest = None;
        let mut known: HashMap<*const (), usize> = HashMap::new();
        // Open containers, each with its next child and the greatest depth below it so far. An
        // explicit stack, because the value may already be deeper than the limit.
        let mut open: Vec<(&Value, usize, usize)> = vec![(self, 0, 0)];
        loop {
            let nested = open.len();
            let Some((v, next, below)) = open.last_mut() else {
                return (0, None);
            };
            let kid = match v {
                Value::Arr(a) => {
                    let i = (*next..a.len()).find(|i| a[*i].is_container());
                    i.map(|i| (i, &a[i]))
                }
                Value::Obj(o) => {
                    let i = (*next..o.len()).find(|i| o.at(*i).1.is_container());
                    i.map(|i| (i, &o.at(i).1))
                }
                _ => None,
            };
            if let Some((i, kid)) = kid {
                *next = i + 1;
                let seen = address(kid).and_then(|p| known.get(&p).copied());
                if let Some(d) = last.depth_of(kid).or(seen) {
                    if d > *below {
                        *below = d;
                        if nested == 1 {
                            deepest = Some(kid);
                        }
                    }
                } else if nested > limit {
                    return (limit + 1, None);
                } else {
                    open.push((kid, 0, 0));
                }
                continue;
            }
            let depth = *below + 1;
            if let Some(p) = address(v) {
                known.insert(p, depth);
            }
            let done = *v;
            open.pop();
            let Some(up) = open.last_mut() else {
                return (depth, deepest);
            };
            if depth > up.2 {
                up.2 = depth;
                if nested == 2 {
                    deepest = Some(done);
                }
            }
        }
    }
    pub fn is_container(&self) -> bool {
        matches!(self, Value::Arr(_) | Value::Obj(_))
    }
    pub fn to_json(&self) -> String {
        let mut out = Vec::new();
        crate::write::compact(&mut out, self);
        // The writer only emits UTF-8.
        String::from_utf8(out).unwrap_or_default()
    }
    /// The string itself, or compact JSON for anything else.
    pub fn text(&self) -> JStr {
        match self {
            Value::Str(s) => s.clone(),
            v => JStr::new(&v.to_json()),
        }
    }
    pub fn describe(&self) -> String {
        format!("{} ({})", self.kind(), preview(self, 14))
    }
}

/// Relation: a NaN on the left is less than anything. Total: two NaNs tie, for sorting.
#[derive(Clone, Copy, PartialEq)]
pub enum Rule {
    Relation,
    Total,
}

fn cmp_num(a: &Value, b: &Value, rule: Rule) -> Ordering {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => return x.cmp(y),
        (Value::Lit(x), Value::Lit(y)) => return num::cmp_literal(&x.text, &y.text),
        (Value::Int(x), Value::Lit(y)) => return num::cmp_literal(&x.to_string(), &y.text),
        (Value::Lit(x), Value::Int(y)) => return num::cmp_literal(&x.text, &y.to_string()),
        _ => {}
    }
    let (x, y) = (a.as_f64().unwrap_or(0.0), b.as_f64().unwrap_or(0.0));
    if x.is_nan() {
        return if y.is_nan() && rule == Rule::Total {
            Ordering::Equal
        } else {
            Ordering::Less
        };
    }
    x.partial_cmp(&y).unwrap_or(Ordering::Greater)
}

pub fn cmp(a: &Value, b: &Value, rule: Rule) -> Ordering {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => x.as_str().cmp(y.as_str()),
        (Value::Arr(x), Value::Arr(y)) => {
            for (p, q) in x.iter().zip(y.iter()) {
                let c = cmp(p, q, rule);
                if c != Ordering::Equal {
                    return c;
                }
            }
            x.len().cmp(&y.len())
        }
        (Value::Obj(x), Value::Obj(y)) => {
            let (p, q) = (x.sorted(), y.sorted());
            let keys = p.iter().map(|e| e.0.as_str());
            let c = keys.cmp(q.iter().map(|e| e.0.as_str()));
            if c != Ordering::Equal {
                return c;
            }
            for (m, n) in p.iter().zip(&q) {
                let c = cmp(&m.1, &n.1, rule);
                if c != Ordering::Equal {
                    return c;
                }
            }
            Ordering::Equal
        }
        _ if a.is_num() && b.is_num() => cmp_num(a, b, rule),
        _ => a.rank().cmp(&b.rank()),
    }
}

pub fn eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Arr(x), Value::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| eq(p, q))
        }
        (Value::Obj(x), Value::Obj(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq(v, w)))
        }
        _ if a.is_num() && b.is_num() => {
            let nan = |v: &Value| v.as_f64().is_some_and(f64::is_nan);
            !nan(a) && !nan(b) && cmp_num(a, b, Rule::Relation) == Ordering::Equal
        }
        _ => a.rank() == b.rank(),
    }
}

fn clip(mut text: String, close: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text;
    }
    let mut n = limit - 3 - close.len();
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    text.truncate(n);
    text + "..." + close
}

fn preview_into(out: &mut Vec<u8>, v: &Value, limit: usize) {
    if out.len() > limit {
        return;
    }
    match v {
        Value::Str(s) => preview_str_into(out, s, limit),
        Value::Arr(a) if !a.is_empty() => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if out.len() > limit {
                    return;
                }
                if i > 0 {
                    out.push(b',');
                }
                preview_into(out, x, limit);
            }
            out.push(b']');
        }
        Value::Obj(o) if !o.is_empty() => {
            out.push(b'{');
            for (i, (k, x)) in o.iter().enumerate() {
                if out.len() > limit {
                    return;
                }
                if i > 0 {
                    out.push(b',');
                }
                preview_str_into(out, k, limit);
                out.push(b':');
                preview_into(out, x, limit);
            }
            out.push(b'}');
        }
        _ => crate::write::compact(out, v),
    }
}

fn preview_str_into(out: &mut Vec<u8>, s: &str, limit: usize) {
    let mut n = s.len().min(limit + 1);
    while !s.is_char_boundary(n) {
        n += 1;
    }
    crate::write::string(out, &s[..n], false);
}

/// jq formats values into a small buffer: `limit` excludes the terminating NUL.
pub fn preview(v: &Value, limit: usize) -> String {
    let close = match v {
        Value::Str(_) => "\"",
        Value::Arr(_) => "]",
        Value::Obj(_) => "}",
        _ => "",
    };
    let mut out = Vec::new();
    preview_into(&mut out, v, limit);
    clip(String::from_utf8(out).unwrap_or_default(), close, limit)
}

pub type Res<T> = Result<T, String>;

/// An upper bound on how deep any value nests, once one may be deeper than a parsed document.
/// Zero until then.
static DEEPEST: AtomicUsize = AtomicUsize::new(0);

/// Whether nesting has to be watched.
pub fn is_deep() -> bool {
    DEEPEST.load(atomic::Ordering::Relaxed) != 0
}

/// A measured container. The weak reference keeps the address from being reused and makes a write
/// through `Rc::make_mut` move the contents elsewhere.
enum Measured {
    Arr(Weak<Vec<Value>>, usize),
    Obj(Weak<Obj>, usize),
}

/// The value measured last and its deepest child, so that a loop which keeps wrapping or editing
/// one value does not walk it again every time.
#[derive(Default)]
struct Last([Option<Measured>; 2]);

thread_local! {
    static LAST: RefCell<Last> = RefCell::default();
}

impl Measured {
    fn new(v: &Value, depth: usize) -> Option<Measured> {
        match v {
            Value::Arr(a) => Some(Measured::Arr(Rc::downgrade(a), depth)),
            Value::Obj(o) => Some(Measured::Obj(Rc::downgrade(o), depth)),
            _ => None,
        }
    }
}

impl Last {
    fn depth_of(&self, v: &Value) -> Option<usize> {
        self.0.iter().flatten().find_map(|m| match (m, v) {
            (Measured::Arr(w, d), Value::Arr(a)) if w.as_ptr() == Rc::as_ptr(a) => Some(*d),
            (Measured::Obj(w, d), Value::Obj(o)) if w.as_ptr() == Rc::as_ptr(o) => Some(*d),
            _ => None,
        })
    }
}

/// Measures a value that will sit `above` levels down and refuses it if that is too deep.
pub fn note_deep(v: &Value, above: usize) -> Res<()> {
    let limit = MAX_TREE.saturating_sub(above);
    let depth = LAST.with_borrow_mut(|last| {
        let (depth, child) = v.depth(limit, last);
        if depth >= 64 && depth <= limit {
            let child = child.and_then(|c| Measured::new(c, depth - 1));
            *last = Last([Measured::new(v, depth), child]);
        }
        depth
    });
    if above + depth > MAX_TREE {
        return Err("Path too deep".into());
    }
    DEEPEST.fetch_max(above + depth, atomic::Ordering::Relaxed);
    Ok(())
}

/// Checks a constructed value.
pub fn guard(v: Value) -> Res<Value> {
    guard_by(v, 1)
}

/// Checks the result of an operation that adds up to `by` levels. The value is measured only once
/// the bound on every value has run out.
pub fn guard_by(v: Value, by: usize) -> Res<Value> {
    let bound = DEEPEST.load(atomic::Ordering::Relaxed);
    if bound == 0 || !v.is_container() {
        return Ok(v);
    }
    if bound + by <= MAX_TREE {
        DEEPEST.store(bound + by, atomic::Ordering::Relaxed);
        return Ok(v);
    }
    note_deep(&v, 0)?;
    Ok(v)
}

/// `==`. As in jq, a container equals itself even when it holds NaN.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Arr(x), Value::Arr(y)) if Rc::ptr_eq(x, y) => true,
        (Value::Obj(x), Value::Obj(y)) if Rc::ptr_eq(x, y) => true,
        _ => eq(a, b),
    }
}

pub fn arith_err(a: &Value, b: &Value, how: &str) -> String {
    format!("{} and {} cannot be {how}", a.describe(), b.describe())
}

pub fn add(a: Value, b: Value) -> Res<Value> {
    match (a, b) {
        (Value::Null, x) | (x, Value::Null) => Ok(x),
        (Value::Str(mut x), Value::Str(y)) => {
            x.push_str(&y);
            Ok(Value::Str(x))
        }
        (Value::Arr(mut x), Value::Arr(y)) => {
            if x.is_empty() {
                return Ok(Value::Arr(y));
            }
            if Rc::get_mut(&mut x).is_none() {
                let mut v = Vec::with_capacity(x.len() + y.len());
                v.extend_from_slice(&x);
                x = Rc::new(v);
            }
            let v = Rc::make_mut(&mut x);
            match Rc::try_unwrap(y) {
                Ok(mut y) => v.append(&mut y),
                Err(y) => v.extend_from_slice(&y),
            }
            Ok(Value::Arr(x))
        }
        (Value::Obj(mut x), Value::Obj(y)) => {
            if y.is_empty() {
                return Ok(Value::Obj(x));
            }
            let o = Rc::make_mut(&mut x);
            for (k, v) in take_rc(y).into_items() {
                o.set(k, v);
            }
            Ok(Value::Obj(x))
        }
        (a, b) => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => Ok(Value::Num(x + y)),
            _ => Err(arith_err(&a, &b, "added")),
        },
    }
}

/// A hashable stand-in for scalars whose equality needs no numeric care.
#[derive(PartialEq, Eq, Hash)]
enum Key<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Str(&'a str),
}

fn hash_key(v: &Value) -> Option<Key<'_>> {
    const EXACT: i64 = 1 << 53;
    Some(match v {
        Value::Null => Key::Null,
        Value::Bool(b) => Key::Bool(*b),
        Value::Int(i) if i.abs() <= EXACT => Key::Int(*i),
        Value::Num(f) if f.abs() <= EXACT as f64 && f.trunc() == *f => Key::Int(*f as i64),
        Value::Str(s) => Key::Str(s),
        _ => return None,
    })
}

/// Membership tests against many scalars at once; falls back to scanning.
pub struct Set<'a> {
    keys: Option<std::collections::HashSet<Key<'a>>>,
    all: &'a [Value],
}

impl<'a> Set<'a> {
    pub fn new(all: &'a [Value], probes: usize) -> Set<'a> {
        let keys = if all.len() >= 16 && probes >= 16 {
            all.iter().map(hash_key).collect()
        } else {
            None
        };
        Set { keys, all }
    }
    pub fn has(&self, v: &Value) -> bool {
        if let Some(set) = &self.keys {
            if let Some(k) = hash_key(v) {
                return set.contains(&k);
            }
            if v.is_container() {
                return false;
            }
        }
        self.all.iter().any(|x| eq(v, x))
    }
}

pub fn sub(a: Value, b: Value) -> Res<Value> {
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        return Ok(Value::Num(x - y));
    }
    match (a, b) {
        (Value::Arr(x), Value::Arr(y)) => {
            let gone = Set::new(&y, x.len());
            let keep = x.iter().filter(|v| !gone.has(v)).cloned().collect();
            Ok(Value::arr(keep))
        }
        (a, b) => Err(arith_err(&a, &b, "subtracted")),
    }
}

fn repeat(s: &JStr, n: f64) -> Res<Value> {
    if n.is_nan() || n < 0.0 {
        return Ok(Value::Null);
    }
    if s.is_empty() || n < 1.0 {
        return Ok(Value::from(""));
    }
    const LIMIT: f64 = 2_147_483_647.0;
    if n.trunc() > (LIMIT / s.len() as f64).trunc() {
        return Err("Repeat string result too long".into());
    }
    Ok(Value::from(s.repeat(n as usize)))
}

fn deep_merge(a: Rc<Obj>, b: Rc<Obj>) -> Rc<Obj> {
    let mut a = a;
    let o = Rc::make_mut(&mut a);
    for (k, v) in take_rc(b).into_items() {
        match (o.find(&k), v) {
            (Some(i), Value::Obj(new)) if matches!(o.at(i).1, Value::Obj(_)) => {
                let slot = o.at_mut(i);
                if let Value::Obj(old) = std::mem::replace(slot, Value::Null) {
                    *slot = Value::Obj(deep_merge(old, new));
                }
            }
            (Some(i), v) => *o.at_mut(i) = v,
            (None, v) => o.push_new(k, v),
        }
    }
    a
}

pub fn mul(a: Value, b: Value) -> Res<Value> {
    match (a, b) {
        (Value::Obj(x), Value::Obj(y)) => Ok(Value::Obj(deep_merge(x, y))),
        (Value::Str(s), n) | (n, Value::Str(s)) if n.is_num() => {
            repeat(&s, n.as_f64().unwrap_or(0.0))
        }
        (a, b) => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => Ok(Value::Num(x * y)),
            _ => Err(arith_err(&a, &b, "multiplied")),
        },
    }
}

pub fn split(s: &str, sep: &str) -> Value {
    if s.is_empty() {
        return Value::arr(vec![]);
    }
    if sep.is_empty() {
        let mut b = [0; 4];
        return Value::arr(
            s.chars()
                .map(|c| Value::from(&*c.encode_utf8(&mut b)))
                .collect(),
        );
    }
    Value::arr(s.split(sep).map(Value::from).collect())
}

pub fn div(a: Value, b: Value) -> Res<Value> {
    match (&a, &b) {
        (Value::Str(x), Value::Str(y)) => return Ok(split(x, y)),
        _ => {
            if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
                if y == 0.0 {
                    return Err(arith_err(&a, &b, "divided because the divisor is zero"));
                }
                return Ok(Value::Num(x / y));
            }
        }
    }
    Err(arith_err(&a, &b, "divided"))
}

pub fn modulo(a: Value, b: Value) -> Res<Value> {
    let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) else {
        return Err(arith_err(&a, &b, "divided (remainder)"));
    };
    if x.is_nan() || y.is_nan() {
        return Ok(Value::Num(f64::NAN));
    }
    // `as` saturates, like jq's cast to intmax_t.
    let (n, d) = (x as i64, y as i64);
    if d == 0 {
        let how = "divided (remainder) because the divisor is zero";
        return Err(arith_err(&a, &b, how));
    }
    Ok(Value::Num(n.wrapping_rem(d) as f64))
}

pub fn negate(v: &Value) -> Res<Value> {
    Ok(match v {
        Value::Int(i) => Value::Int(-i),
        Value::Num(f) => Value::Num(-f),
        Value::Lit(l) => match l.text.strip_prefix('-') {
            Some(t) => Value::literal(t),
            None if num::literal_is_zero(&l.text) => v.clone(),
            None => Value::literal(&format!("-{}", l.text)),
        },
        _ => return Err(format!("{} cannot be negated", v.describe())),
    })
}

/// `length` of a number: a literal only loses its minus sign.
pub fn magnitude(v: &Value) -> Value {
    match v {
        Value::Int(i) => Value::Int(i.abs()),
        Value::Num(f) => Value::Num(f.abs()),
        Value::Lit(l) => match l.text.strip_prefix('-') {
            Some(t) => Value::literal(t),
            None => v.clone(),
        },
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_are_clipped_like_jq() {
        assert_eq!(
            Value::from("aaaaaaaaaaaaaaaaaaaa").describe(),
            "string (\"aaaaaaaaaa...\")".replace("aaaaaaaaaa...", "aaaaaaaaa...")
        );
        assert_eq!(Value::Null.describe(), "null (null)");
    }

    #[test]
    fn wide_objects_keep_order_and_lookups() {
        let mut o = Obj::new();
        for i in 0..100 {
            o.set(format!("k{i}").into(), Value::Int(i));
        }
        for _ in 0..5 {
            assert!(o.get("k77").is_some_and(|v| eq(v, &Value::Int(77))));
        }
        o.retain(|i| i != 3);
        assert_eq!(o.find("k4"), Some(3));
        o.set("new".into(), Value::Null);
        assert_eq!(o.at(99).0.as_str(), "new");
    }

    #[test]
    fn literal_and_computed_zero_negate_differently() {
        assert_eq!(negate(&Value::Int(0)).unwrap().to_json(), "0");
        assert_eq!(negate(&Value::Num(0.0)).unwrap().to_json(), "-0");
    }
}
