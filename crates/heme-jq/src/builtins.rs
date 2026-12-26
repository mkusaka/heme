//! Builtins that work on values. The ones that run filters are in `eval.rs`.
use crate::eval::{Exc, Out, R, fail, iterable, iterate};
use crate::json::{self, Keys};
use crate::jstr::JStr;
use crate::ops::{BUILTINS, Op};
use crate::value::{self, Obj, Rule, Value, arith_err, take_rc};
use crate::{format, math, paths, time};
use std::cmp::Ordering;
use std::rc::Rc;

/// Length-like: what `reverse`, `bsearch`, and `combinations` ask before indexing.
fn is_empty(v: &Value) -> R<bool> {
    Ok(length(v)?.as_f64() == Some(0.0))
}

pub fn length(v: &Value) -> R<Value> {
    Ok(match v {
        Value::Null => Value::Int(0),
        Value::Bool(_) => return fail(format!("{} has no length", v.describe())),
        Value::Str(s) => Value::len(s.chars().count()),
        Value::Arr(a) => Value::len(a.len()),
        Value::Obj(o) => Value::len(o.len()),
        n => value::magnitude(n),
    })
}

/// `arrays`, `scalars`, and the like: they pass their input through or drop it.
pub fn selects(op: Op) -> bool {
    matches!(
        op,
        Op::Arrays
            | Op::Objects
            | Op::Iterables
            | Op::Booleans
            | Op::Values
            | Op::Numbers
            | Op::Strings
            | Op::Scalars
            | Op::Finites
            | Op::Normals
            | Op::Nulls
    )
}

pub fn is_kind(op: Op, v: &Value) -> bool {
    let num = |f: fn(f64) -> bool| v.as_f64().is_some_and(f);
    match op {
        Op::Arrays => matches!(v, Value::Arr(_)),
        Op::Objects => matches!(v, Value::Obj(_)),
        Op::Iterables => v.is_container(),
        Op::Booleans => matches!(v, Value::Bool(_)),
        Op::Numbers => v.is_num(),
        Op::Normals | Op::Isnormal => num(f64::is_normal),
        Op::Finites | Op::Isfinite => num(|f| !f.is_infinite()),
        Op::Isnan => num(f64::is_nan),
        Op::Isinfinite => num(f64::is_infinite),
        Op::Strings => matches!(v, Value::Str(_)),
        Op::Nulls => matches!(v, Value::Null),
        Op::Values => !matches!(v, Value::Null),
        _ => !v.is_container(),
    }
}

fn stderr(text: &[u8]) {
    use std::io::Write;
    // A diagnostic that cannot be written is dropped.
    let _ = std::io::stderr().write_all(text);
}

pub fn debug(v: &Value) {
    stderr(format!("[\"DEBUG:\",{}]\n", v.to_json()).as_bytes());
}

pub fn halt_error(v: &Value, code: &Value) -> Exc {
    let Some(x) = code.as_f64() else {
        let msg = format!("{} halt_error/1: number required", v.describe());
        return Exc::from(msg);
    };
    match v {
        Value::Str(s) => stderr(s.as_bytes()),
        Value::Null => {}
        v => stderr((v.to_json() + "\n").as_bytes()),
    }
    let limit = 2_147_483_648.0;
    let ok = x > -limit && x < limit;
    Exc::Halt(if ok { x as i64 % 256 } else { 0 })
}

/// Strips White_Space scalars, which is what jq's table holds.
fn trim(op: Op, v: &Value) -> R<Value> {
    let Value::Str(s) = v else {
        return fail("trim input must be a string");
    };
    let t = match op {
        Op::Ltrim => s.trim_start(),
        Op::Rtrim => s.trim_end(),
        _ => s.trim(),
    };
    Ok(if t.len() == s.len() {
        v.clone()
    } else {
        Value::from(t)
    })
}

fn implode(v: &Value) -> R<Value> {
    let Value::Arr(a) = v else {
        return fail("implode input must be an array");
    };
    let mut out = String::with_capacity(a.len());
    for x in a.iter() {
        let cp = x.as_f64().filter(|f| !f.is_nan());
        let Some(cp) = cp else {
            let what = if x.is_num() {
                "number (null)".into()
            } else {
                x.describe()
            };
            return fail(format!(
                "{what} can't be imploded, unicode codepoint needs to be numeric"
            ));
        };
        let c = if cp <= -1.0 {
            None
        } else {
            char::from_u32(cp as u32)
        };
        out.push(c.unwrap_or('\u{fffd}'));
    }
    Ok(Value::from(out))
}

fn transpose(v: &Value) -> R<Value> {
    iterable(v)?;
    let mut rows = vec![];
    iterate(v.clone(), false, &mut |r| {
        rows.push(r);
        Ok(())
    })?;
    let (mut wide, mut bad) = (0, None);
    for r in &rows {
        match r {
            Value::Arr(a) => wide = wide.max(a.len()),
            Value::Null => {}
            r => {
                // jq measures every row before reading the first column.
                if length(r)?.as_f64().is_some_and(|n| n > 0.0) {
                    wide = wide.max(1);
                }
                bad = bad.or(Some(r));
            }
        }
    }
    if let Some(r) = bad.filter(|_| wide > 0) {
        paths::step(r.clone(), &Value::Int(0), false)?;
    }
    let cell = |r: &Value, c: usize| match r {
        Value::Arr(a) => a.get(c).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let col = |c| Value::arr(rows.iter().map(|r| cell(r, c)).collect());
    Ok(Value::arr((0..wide).map(col).collect()))
}

pub fn to_entries(v: &Value) -> R<Value> {
    let entry = |k: Value, v: &Value| {
        Value::obj(Obj::from_unique(vec![
            ("key".into(), k),
            ("value".into(), v.clone()),
        ]))
    };
    Ok(Value::arr(match v {
        Value::Obj(o) => o
            .iter()
            .map(|(k, v)| entry(Value::Str(k.clone()), v))
            .collect(),
        Value::Arr(a) => (0..a.len()).map(|i| entry(Value::len(i), &a[i])).collect(),
        v => return fail(format!("{} has no keys", v.describe())),
    }))
}

pub fn from_entries(items: &[Value]) -> R<Value> {
    let mut out = Obj::new();
    for e in items {
        paths::step(e.clone(), &Value::from("key"), false)?;
        let field = |k: &str| match e {
            Value::Obj(o) => o.get(k).cloned(),
            _ => None,
        };
        let names = ["key", "Key", "name"];
        let key = names
            .iter()
            .find_map(|k| field(k).filter(Value::truthy))
            .or_else(|| field("Name"))
            .unwrap_or(Value::Null);
        let v = field("value").or_else(|| field("Value"));
        match key {
            Value::Str(k) => out.set(k, v.unwrap_or(Value::Null)),
            k => return fail(format!("Cannot use {} as object key", k.describe())),
        }
    }
    Ok(Value::obj(out))
}

/// `add`. A type error names the first item of a string or array sum, as jq does.
fn add_all(v: Value) -> R<Value> {
    let mut acc = Value::Null;
    let mut first: Option<Value> = None;
    iterate(v, false, &mut |x| {
        if matches!(x, Value::Null) {
            return Ok(());
        }
        let Some(f) = &first else {
            first = Some(match &x {
                Value::Str(_) | Value::Arr(_) => x.clone(),
                _ => Value::Null,
            });
            acc = x;
            return Ok(());
        };
        if !matches!(f, Value::Null) && !f.same_kind(&x) {
            return Err(arith_err(f, &x, "added").into());
        }
        let mut sum = std::mem::replace(&mut acc, Value::Null);
        // A failed sum names the total, which is no longer a literal.
        if let Some(n) = sum.as_f64().filter(|_| !x.is_num()) {
            sum = Value::Num(n);
        }
        acc = value::add(sum, x)?;
        Ok(())
    })?;
    Ok(acc)
}

fn flatten(v: Value, depth: f64) -> R<Value> {
    fn go(v: Value, depth: f64, out: &mut Vec<Value>) -> R {
        iterate(v, false, &mut |x| {
            if matches!(x, Value::Arr(_)) && depth != 0.0 {
                return go(x, depth - 1.0, out);
            }
            out.push(x);
            Ok(())
        })
    }
    let mut out = vec![];
    go(v, depth, &mut out)?;
    Ok(Value::arr(out))
}

fn flatten_by(v: &Value, d: &Value) -> R<Value> {
    let depth = match d {
        Value::Null | Value::Bool(_) => -1.0,
        d => match d.as_f64() {
            Some(x) => x,
            None => {
                // The depth is only subtracted from on meeting a nested array.
                if v.is_container() {
                    iterate(v.clone(), false, &mut |x| match x {
                        Value::Arr(_) => Err(arith_err(d, &Value::Num(1.0), "subtracted").into()),
                        _ => Ok(()),
                    })?;
                }
                0.0
            }
        },
    };
    if depth.is_nan() || depth < 0.0 {
        return fail("flatten depth must not be negative");
    }
    flatten(v.clone(), depth)
}

pub fn fromjson(v: &Value, keys: &mut Keys) -> R<Value> {
    let Value::Str(s) = v else {
        return fail(format!("{} only strings can be parsed", v.describe()));
    };
    let r = json::single(json::strip_bom(s.as_bytes()), keys);
    r.map_err(|m| format!("{m} (while parsing '{}')", json::before_nul(s)).into())
}

/// A stable merge sort. The standard sort may panic when an order is not total, and jq's is not
/// quite: exact literals and rounded doubles can disagree.
pub fn stable_sort<T>(v: &mut Vec<T>, cmp: impl Fn(&T, &T) -> Ordering) {
    if v.windows(2).all(|w| cmp(&w[0], &w[1]) != Ordering::Greater) {
        return;
    }
    let n = v.len();
    let mut idx: Vec<u32> = (0..n as u32).collect();
    let mut tmp = idx.clone();
    let mut width = 1;
    while width < n {
        for lo in (0..n).step_by(width * 2) {
            let mid = (lo + width).min(n);
            let hi = (lo + width * 2).min(n);
            let (mut i, mut j) = (lo, mid);
            for slot in &mut tmp[lo..hi] {
                let left = j >= hi
                    || (i < mid && cmp(&v[idx[j] as usize], &v[idx[i] as usize]) != Ordering::Less);
                let from = if left { &mut i } else { &mut j };
                *slot = idx[*from];
                *from += 1;
            }
        }
        std::mem::swap(&mut idx, &mut tmp);
        width *= 2;
    }
    let mut old: Vec<Option<T>> = v.drain(..).map(Some).collect();
    v.extend(idx.into_iter().filter_map(|i| old[i as usize].take()));
}

/// Whether a slice of scalars has one kind whose order is total.
fn plain<'a>(mut it: impl Iterator<Item = &'a Value>) -> bool {
    let kind = |v: &Value| match v {
        Value::Str(_) => 1,
        Value::Int(_) => 2,
        Value::Num(f) if !f.is_nan() => 3,
        _ => 0,
    };
    let Some(k) = it.next().map(kind) else {
        return true;
    };
    k != 0 && it.all(|v| kind(v) == k)
}

fn sort_values(v: &mut Vec<Value>) {
    let order = |a: &Value, b: &Value| value::cmp(a, b, Rule::Total);
    if plain(v.iter()) {
        v.sort_by(order);
    } else {
        stable_sort(v, order);
    }
}

fn order_err(v: &Value, keys: &Value, how: &str) -> Exc {
    format!("{} and {} cannot be {how}", v.describe(), keys.describe()).into()
}
const NOT_SORTED: &str = "sorted, as they are not both arrays";

fn sort(op: Op, v: Value) -> R<Value> {
    let Value::Arr(a) = v else {
        if op == Op::Sort {
            let what = v.describe();
            return fail(format!("{what} cannot be sorted, as it is not an array"));
        }
        let mut keys = vec![];
        iterate(v.clone(), false, &mut |x| {
            keys.push(Value::arr(vec![x]));
            Ok(())
        })?;
        return Err(order_err(&v, &Value::arr(keys), NOT_SORTED));
    };
    let int = |v: &Value| match v {
        Value::Int(i) => Some(*i),
        _ => None,
    };
    // Integers of up to 18 digits sort as machine words.
    if a.len() >= 32
        && let Some(mut ints) = a.iter().map(int).collect::<Option<Vec<i64>>>()
    {
        ints.sort_unstable();
        if op == Op::Unique {
            ints.dedup();
        }
        return Ok(Value::arr(ints.into_iter().map(Value::Int).collect()));
    }
    let mut a = take_rc(a);
    sort_values(&mut a);
    if op == Op::Unique {
        a.dedup_by(|b, a| value::eq(a, b));
    }
    Ok(Value::arr(a))
}

/// Whether `x` replaces the best so far: ties favor the last maximum and the first minimum.
fn better(op: Op, x: &Value, best: &Value) -> bool {
    let less = value::cmp(x, best, Rule::Relation) == Ordering::Less;
    less == matches!(op, Op::Min | Op::MinBy)
}

fn extreme(op: Op, v: Value) -> R<Value> {
    let Value::Arr(a) = &v else {
        return Err(order_err(&v, &v, "iterated over"));
    };
    let best = a.iter().reduce(|b, x| if better(op, x, b) { x } else { b });
    Ok(best.cloned().unwrap_or(Value::Null))
}

/// `sort_by`, `group_by`, `unique_by`, `min_by`, and `max_by`, given each item's keys.
pub fn by_key(op: Op, v: Value, keys: Vec<Vec<Value>>) -> R<Value> {
    let pick = matches!(op, Op::MinBy | Op::MaxBy);
    let Value::Arr(a) = v else {
        let keys = Value::arr(keys.into_iter().map(Value::arr).collect());
        let how = if pick { "iterated over" } else { NOT_SORTED };
        return Err(order_err(&v, &keys, how));
    };
    // A single key orders exactly like the one-element list jq builds from it.
    let keys: Vec<Value> = if keys.iter().all(|k| k.len() == 1) {
        keys.into_iter().flatten().collect()
    } else {
        keys.into_iter().map(Value::arr).collect()
    };
    if pick {
        let best = (0..a.len()).reduce(|b, i| if better(op, &keys[i], &keys[b]) { i } else { b });
        return Ok(best.map_or(Value::Null, |i| a[i].clone()));
    }
    let total = plain(keys.iter());
    let mut rows: Vec<(Value, Value)> = keys.into_iter().zip(take_rc(a)).collect();
    let order = |a: &(Value, Value), b: &(Value, Value)| value::cmp(&a.0, &b.0, Rule::Total);
    if total {
        rows.sort_by(order);
    } else {
        stable_sort(&mut rows, order);
    }
    if op == Op::SortBy {
        return Ok(Value::arr(rows.into_iter().map(|r| r.1).collect()));
    }
    let mut out: Vec<Value> = vec![];
    let mut group: Vec<Value> = vec![];
    let mut prev: Option<Value> = None;
    for (k, v) in rows {
        let joins = prev.as_ref().is_some_and(|p| value::eq(p, &k));
        prev = Some(k);
        if op == Op::UniqueBy {
            if !joins {
                out.push(v);
            }
            continue;
        }
        if !joins && !group.is_empty() {
            out.push(Value::arr(std::mem::take(&mut group)));
        }
        group.push(v);
    }
    if !group.is_empty() {
        out.push(Value::arr(group));
    }
    Ok(Value::arr(out))
}

pub fn nullary(op: Op, v: Value) -> R<Value> {
    let need_str = |v: &Value, name: &str| match v {
        Value::Str(s) => Ok(s.clone()),
        _ => fail::<JStr>(format!("{name} input must be a string")),
    };
    Ok(match op {
        Op::HaveDecnum | Op::HaveLiteralNumbers => Value::Bool(true),
        Op::Nan => Value::Num(f64::NAN),
        Op::Infinite => Value::Num(f64::INFINITY),
        Op::Type => Value::from(v.kind()),
        Op::Length => length(&v)?,
        Op::Utf8bytelength => match &v {
            Value::Str(s) => Value::len(s.len()),
            v => {
                return fail(format!(
                    "{} only strings have UTF-8 byte length",
                    v.describe()
                ));
            }
        },
        Op::Isnan | Op::Isinfinite | Op::Isfinite | Op::Isnormal => Value::Bool(is_kind(op, &v)),
        Op::Error => return Err(Exc::Err(v)),
        Op::Halt => return Err(Exc::Halt(0)),
        Op::HaltError => return Err(halt_error(&v, &Value::Int(5))),
        Op::Debug => {
            debug(&v);
            v
        }
        Op::Stderr => {
            stderr(v.text().as_bytes());
            v
        }
        Op::Env => {
            let mut o = Obj::new();
            for (k, x) in std::env::vars_os() {
                let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
                o.set(text(&k).into(), Value::from(text(&x)));
            }
            Value::obj(o)
        }
        Op::Builtins => {
            let it = BUILTINS.iter();
            Value::arr(
                it.map(|(o, n)| Value::from(format!("{}/{n}", o.name())))
                    .collect(),
            )
        }
        Op::Now => Value::Num(time::now()),
        Op::Gmtime | Op::Localtime => time::broken_down(op, &v)?,
        Op::Mktime => time::mktime(&v)?,
        Op::Fromdate | Op::Fromdateiso8601 => time::from_iso(&v)?,
        Op::Todate | Op::Todateiso8601 => time::to_iso(&v)?,
        Op::Sort | Op::Unique => sort(op, v)?,
        Op::Min | Op::Max => extreme(op, v)?,
        Op::Add => add_all(v)?,
        Op::First => paths::step(v, &Value::Int(0), false)?.unwrap_or(Value::Null),
        Op::Last => paths::step(v, &Value::Int(-1), false)?.unwrap_or(Value::Null),
        Op::Reverse => match v {
            Value::Arr(a) => {
                let mut a = take_rc(a);
                a.reverse();
                Value::arr(a)
            }
            v if is_empty(&v)? => Value::arr(vec![]),
            v => {
                let last = value::sub(length(&v)?, Value::Int(1))?;
                paths::step(v, &last, false)?;
                Value::arr(vec![])
            }
        },
        Op::Keys | Op::KeysUnsorted => match &v {
            Value::Obj(o) => {
                let mut ks: Vec<JStr> = o.iter().map(|e| e.0.clone()).collect();
                if op == Op::Keys {
                    ks.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
                }
                Value::arr(ks.into_iter().map(Value::Str).collect())
            }
            Value::Arr(a) => Value::arr((0..a.len()).map(Value::len).collect()),
            v => return fail(format!("{} has no keys", v.describe())),
        },
        Op::ToEntries => to_entries(&v)?,
        Op::FromEntries => {
            let mut items = vec![];
            iterate(v, false, &mut |x| {
                items.push(x);
                Ok(())
            })?;
            from_entries(&items)?
        }
        Op::Transpose => transpose(&v)?,
        Op::Flatten => flatten(v, -1.0)?,
        Op::Tostring => Value::Str(v.text()),
        Op::Tojson => Value::from(v.to_json()),
        Op::Tonumber => {
            let n = match &v {
                Value::Str(s) => json::loose_number(s),
                v if v.is_num() => Some(v.clone()),
                _ => None,
            };
            match n {
                Some(n) => n,
                None => return fail(format!("{} cannot be parsed as a number", v.describe())),
            }
        }
        Op::Toboolean => match &v {
            Value::Bool(_) => v,
            Value::Str(s) if matches!(s.as_str(), "true" | "false") => {
                Value::Bool(s.as_str() == "true")
            }
            v => return fail(format!("{} cannot be parsed as a boolean", v.describe())),
        },
        Op::AsciiDowncase => Value::from(need_str(&v, op.name())?.to_ascii_lowercase()),
        Op::AsciiUpcase => Value::from(need_str(&v, op.name())?.to_ascii_uppercase()),
        Op::Explode => {
            let s = need_str(&v, "explode")?;
            Value::arr(
                s.chars()
                    .map(|c| Value::Int(i64::from(u32::from(c))))
                    .collect(),
            )
        }
        Op::Implode => implode(&v)?,
        Op::Trim | Op::Ltrim | Op::Rtrim => trim(op, &v)?,
        Op::Abs => match &v {
            v if v.is_num() => {
                if value::cmp(v, &Value::Int(0), Rule::Total) == Ordering::Less {
                    value::negate(v)?
                } else {
                    v.clone()
                }
            }
            Value::Null | Value::Bool(_) => {
                return fail(format!("{} cannot be negated", v.describe()));
            }
            _ => v,
        },
        op => math::unary(op, &v)?,
    })
}

fn has(v: &Value, k: &Value) -> R<Value> {
    Ok(Value::Bool(match (v, k) {
        (Value::Null, _) => false,
        (Value::Obj(o), Value::Str(k)) => o.get(k).is_some(),
        (Value::Arr(a), k) if k.is_num() => k
            .as_f64()
            .is_some_and(|f| f > -1.0 && f < a.len() as f64 && !a.is_empty()),
        _ => {
            let (v, k) = (v.kind(), k.kind());
            return fail(format!("Cannot check whether {v} has a {k} key"));
        }
    }))
}

fn contains(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(x), Value::Str(y)) => {
            memchr::memmem::find(x.as_bytes(), y.as_bytes()).is_some()
        }
        (Value::Arr(x), Value::Arr(y)) => {
            // Strings and containers match partially, so only other scalars can use a set.
            let partial = |v: &Value| v.is_container() || matches!(v, Value::Str(_));
            if !y.iter().any(partial) {
                let set = value::Set::new(x, y.len());
                return y.iter().all(|v| set.has(v));
            }
            y.iter().all(|v| x.iter().any(|u| contains(u, v)))
        }
        (Value::Obj(x), Value::Obj(y)) => y
            .iter()
            .all(|(k, v)| x.get(k).is_some_and(|u| contains(u, v))),
        _ => value::eq(a, b),
    }
}

fn contained(a: &Value, b: &Value) -> R<Value> {
    if a.same_kind(b) {
        return Ok(Value::Bool(contains(a, b)));
    }
    let (a, b) = (a.describe(), b.describe());
    fail(format!("{a} and {b} cannot have their containment checked"))
}

fn join(v: &Value, sep: &Value) -> R<Value> {
    let mut out = String::new();
    let mut first = true;
    iterate(v.clone(), false, &mut |x| {
        if !std::mem::take(&mut first) {
            match sep {
                Value::Null => {}
                Value::Str(s) => out.push_str(s),
                sep => return Err(arith_err(&Value::from(&*out), sep, "added").into()),
            }
        }
        match &x {
            Value::Null => {}
            Value::Str(s) => out.push_str(s),
            x if x.is_container() => {
                return Err(arith_err(&Value::from(&*out), x, "added").into());
            }
            x => out.push_str(&x.to_json()),
        }
        Ok(())
    })?;
    Ok(Value::from(out))
}

fn bsearch(v: &Value, want: &Value) -> R<Value> {
    let Value::Arr(a) = v else {
        if !is_empty(v)? {
            paths::step(v.clone(), &Value::Int(0), false)?;
        }
        return Ok(Value::Int(-1));
    };
    let (mut lo, mut hi) = (0, a.len());
    while lo < hi {
        let mid = usize::midpoint(lo, hi);
        match value::cmp(want, &a[mid], Rule::Relation) {
            Ordering::Greater => lo = mid + 1,
            Ordering::Less => hi = mid,
            Ordering::Equal => return Ok(Value::len(mid)),
        }
    }
    Ok(Value::Int(-1 - lo as i64))
}

/// Where `sub` starts inside `a`.
pub fn positions(a: &[Value], sub: &[Value]) -> Value {
    if sub.is_empty() || sub.len() > a.len() {
        return Value::arr(vec![]);
    }
    let starts = 0..=a.len() - sub.len();
    let hit = |i: &usize| sub.iter().zip(&a[*i..]).all(|(x, y)| value::eq(y, x));
    Value::arr(starts.filter(hit).map(Value::len).collect())
}

fn search(op: Op, v: &Value, want: &Value) -> R<Value> {
    let hits = match (v, want) {
        (Value::Arr(a), Value::Arr(s)) => positions(a, s),
        (Value::Arr(a), w) => {
            let it = (0..a.len()).filter(|i| value::eq(&a[*i], w));
            Value::arr(it.map(Value::len).collect())
        }
        (Value::Str(h), Value::Str(n)) => {
            let mut out = vec![];
            if !n.is_empty() {
                let find = memchr::memmem::Finder::new(n.as_bytes());
                let (mut at, mut chars, mut done) = (0, 0, 0);
                // Matches may overlap: resume one character after each.
                while let Some(i) = find.find(&h.as_bytes()[at..]) {
                    let hit = at + i;
                    chars += h[done..hit].chars().count();
                    out.push(Value::len(chars));
                    done = hit;
                    at = hit + h[hit..].chars().next().map_or(1, char::len_utf8);
                }
            }
            Value::arr(out)
        }
        _ => paths::step(v.clone(), want, false)?.unwrap_or(Value::Null),
    };
    let at = |v: Value, k: &Value| Ok::<_, Exc>(paths::step(v, k, false)?.unwrap_or(Value::Null));
    match op {
        Op::Indices => Ok(hits),
        Op::Index => at(hits, &Value::Int(0)),
        _ => {
            let tail = at(hits, &paths::slice_key(Value::Int(-1), Value::Null))?;
            at(tail, &Value::Int(0))
        }
    }
}

fn trimstr(op: Op, v: &Value, affix: &Value) -> R<Value> {
    let (Value::Str(s), Value::Str(a)) = (v, affix) else {
        let name = if op == Op::Rtrimstr {
            "endswith"
        } else {
            "startswith"
        };
        return fail(format!("{name}() requires string inputs"));
    };
    let mut t = s.as_str();
    if op != Op::Rtrimstr {
        t = t.strip_prefix(a.as_str()).unwrap_or(t);
    }
    if op != Op::Ltrimstr {
        t = t.strip_suffix(a.as_str()).unwrap_or(t);
    }
    Ok(if t.len() == s.len() {
        v.clone()
    } else {
        Value::from(t)
    })
}

/// Builtins of one value argument.
pub fn unary(op: Op, v: &Value, a: &Value) -> R<Value> {
    match op {
        Op::Has => has(v, a),
        Op::In => has(a, v),
        Op::Contains => contained(v, a),
        Op::Inside => contained(a, v),
        Op::Ltrimstr | Op::Rtrimstr | Op::Trimstr => trimstr(op, v, a),
        Op::Startswith | Op::Endswith => match (v, a) {
            (Value::Str(s), Value::Str(t)) => Ok(Value::Bool(if op == Op::Startswith {
                s.starts_with(t.as_str())
            } else {
                s.ends_with(t.as_str())
            })),
            _ => fail(format!("{}() requires string inputs", op.name())),
        },
        Op::Split => match (v, a) {
            (Value::Str(s), Value::Str(t)) => Ok(value::split(s, t)),
            _ => fail("split input and separator must be strings"),
        },
        Op::Format => format::apply(v, a),
        Op::Getpath => match a {
            Value::Arr(p) => paths::get(v, p),
            _ => fail("Path must be specified as an array"),
        },
        Op::Delpaths => {
            let Value::Arr(ps) = a else {
                return fail("Paths must be specified as an array");
            };
            let mut all = vec![];
            for p in ps.iter() {
                let Value::Arr(p) = p else {
                    let k = p.kind();
                    return fail(format!("Path must be specified as array, not {k}"));
                };
                all.push(p.to_vec());
            }
            paths::delete(v.clone(), all)
        }
        Op::Nth => Ok(paths::step(v.clone(), a, false)?.unwrap_or(Value::Null)),
        Op::Join => join(v, a),
        Op::Bsearch => bsearch(v, a),
        Op::Indices | Op::Index | Op::Rindex => search(op, v, a),
        Op::Strptime => time::strptime(v, a),
        Op::Strftime | Op::Strflocaltime => time::strftime(op, v, a),
        Op::Flatten => flatten_by(v, a),
        op => fail(format!("{}/1 is not implemented", op.name())),
    }
}

/// Builtins of two value arguments.
pub fn binary(op: Op, v: Value, a: Value, b: Value) -> R<Value> {
    if op == Op::Setpath {
        let Value::Arr(p) = &a else {
            return fail("Path must be specified as an array");
        };
        return paths::set(v, p, b);
    }
    math::binary(op, &a, &b)
}

pub enum Bound {
    /// Not a number, but ordered above zero: jq faults when a value arrives.
    Bad,
    All,
    Count(usize),
}

pub fn count_bound(op: Op, n: &Value) -> R<Bound> {
    if n.is_container() || matches!(n, Value::Str(_)) {
        return Ok(Bound::Bad);
    }
    match value::cmp(n, &Value::Int(0), Rule::Total) {
        Ordering::Less => fail(match op {
            Op::Nth => "nth doesn't support negative indices".into(),
            op => format!("{} doesn't support negative count", op.name()),
        }),
        Ordering::Equal => Ok(Bound::Count(0)),
        Ordering::Greater => {
            let x = n.as_f64().unwrap_or(f64::from(u8::from(n.truthy())));
            if x >= 9_007_199_254_740_992.0 {
                return Ok(Bound::All);
            }
            // A positive literal that rounds to zero still takes one value.
            Ok(Bound::Count(if op == Op::Limit {
                x.ceil().max(1.0) as usize
            } else {
                x as usize
            }))
        }
    }
}

pub fn range_bound(v: &Value) -> R<f64> {
    v.as_f64()
        .map_or_else(|| fail("Range bounds must be numeric"), Ok)
}

const MAX_PICKS: usize = 65_536;

pub fn check_picks(n: usize) -> R {
    if n > MAX_PICKS {
        return fail(format!("combinations count exceeds {MAX_PICKS}"));
    }
    Ok(())
}

pub fn pick_count(n: &Value) -> R<usize> {
    let n = range_bound(n)?;
    if n <= 0.0 {
        return Ok(0);
    }
    // NaN and infinity saturate past the limit.
    let n = if n.is_nan() {
        usize::MAX
    } else {
        n.ceil() as usize
    };
    check_picks(n)?;
    Ok(n)
}

/// An odometer over the pools, the last one turning fastest.
pub fn combinations(v: &Value, repeat: Option<usize>, out: Out) -> R {
    let pool = |v: &Value| -> R<Vec<Value>> {
        let mut items = vec![];
        iterate(v.clone(), false, &mut |x| {
            items.push(x);
            Ok(())
        })?;
        Ok(items)
    };
    let mut pools: Vec<Rc<Vec<Value>>> = vec![];
    match (repeat, v) {
        (Some(0), _) => {}
        (Some(n), v) => {
            let p = Rc::new(pool(v)?);
            if p.is_empty() {
                return Ok(());
            }
            pools = vec![p; n];
        }
        (None, Value::Arr(a)) => {
            for x in a.iter() {
                let p = pool(x)?;
                if p.is_empty() {
                    return Ok(());
                }
                pools.push(Rc::new(p));
            }
        }
        (None, v) => {
            if !is_empty(v)? {
                paths::step(v.clone(), &Value::Int(0), false)?;
            }
        }
    }
    let mut at = vec![0; pools.len()];
    loop {
        let row = pools.iter().zip(&at).map(|(p, i)| p[*i].clone());
        out(Value::arr(row.collect()))?;
        let mut i = pools.len();
        while i > 0 && at[i - 1] + 1 == pools[i - 1].len() {
            i -= 1;
            at[i] = 0;
        }
        if i == 0 {
            return Ok(());
        }
        at[i - 1] += 1;
    }
}

fn event_at(e: &Value, i: i64) -> R<Value> {
    Ok(paths::step(e.clone(), &Value::Int(i), false)?.unwrap_or(Value::Null))
}

fn is_len(v: &Value, n: i64) -> R<bool> {
    Ok(value::eq(&length(v)?, &Value::Num(n as f64)))
}

/// One step of `fromstream`: a completed top-level value, if this event closes one.
pub fn from_event(partial: &mut Option<Value>, e: &Value) -> R<Option<Value>> {
    let path = event_at(e, 0)?;
    let leaf = is_len(e, 2)?;
    if leaf {
        let Value::Arr(p) = &path else {
            return fail("Path must be specified as an array");
        };
        let base = partial.take().unwrap_or(Value::Null);
        *partial = Some(paths::set(base, p, event_at(e, 1)?)?);
    }
    if !is_len(&path, if leaf { 0 } else { 1 })? {
        return Ok(None);
    }
    Ok(Some(partial.take().unwrap_or(Value::Null)))
}

pub fn truncate_event(depth: &Value, e: &Value) -> R<Option<Value>> {
    let path = event_at(e, 0)?;
    if value::cmp(&length(&path)?, depth, Rule::Total) != Ordering::Greater {
        return Ok(None);
    }
    let key = paths::slice_key(depth.clone(), Value::Null);
    let rest = paths::step(path, &key, false)?.unwrap_or(Value::Null);
    Ok(Some(paths::set(e.clone(), &[Value::Int(0)], rest)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_sort_is_stable_and_survives_an_inconsistent_order() {
        let mut v: Vec<(u32, usize)> = (0..200).map(|i| ((i * 7 % 13) as u32, i)).collect();
        let mut want = v.clone();
        want.sort_by_key(|x| x.0);
        stable_sort(&mut v, |a, b| a.0.cmp(&b.0));
        assert_eq!(v, want);
        let mut w: Vec<u32> = (0..100).rev().collect();
        stable_sort(&mut w, |_, _| Ordering::Greater);
        assert_eq!(w.len(), 100);
    }
}
