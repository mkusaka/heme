//! Queries that need one row of an array at a time: `-s` and a top-level array feed the same
//! folds, so `sort_by(f) | last`, `group_by(f) | map(length)`, and `map(f)` never hold the input.
use crate::ast::{Id, Key, Node, Program};
use crate::eval::{Exc, Growth, R, Run};
use crate::fast::matching::is_number;
use crate::fast::plan::{Emit, FastPlan, is_length, steps};
use crate::fast::scan::{Span, Track, WALK, walk_trie};
use crate::fast::stream::Scratch;
use crate::json::{self, Keys};
use crate::jstr::JStr;
use crate::ops::Op;
use crate::paths;
use crate::value::{self, Obj, Rule, Value};
use crate::write::{Format, Style};
use std::cmp::Ordering;
use std::collections::HashMap;

/// What a group contributes when the query never looks at all of its rows.
pub enum Summary {
    Count,
    /// A path into the first or the last row.
    Row {
        last: bool,
        path: Vec<Value>,
    },
    Record(Vec<(JStr, Summary)>),
}

impl Summary {
    fn new(p: &Program, id: Id) -> Option<Summary> {
        if is_length(p, id) {
            return Some(Summary::Count);
        }
        if let Node::Object(entries) = p.node(id) {
            let all = entries.iter().map(|e| match &e.key {
                Key::Name(n) => Some((n.clone(), Summary::new(p, e.value)?)),
                Key::Expr(_) => None,
            });
            return all.collect::<Option<_>>().map(Summary::Record);
        }
        let all = steps(p, id);
        let (first, rest) = all.split_first()?;
        let path = rest.iter().map(|id| match p.node(*id) {
            Node::Index {
                key,
                optional: false,
            } => Some(key.clone()),
            _ => None,
        });
        Some(Summary::Row {
            last: endpoint(p, *first)?,
            path: path.collect::<Option<_>>()?,
        })
    }

    fn needs_last(&self) -> bool {
        match self {
            Summary::Count => false,
            Summary::Row { last, .. } => *last,
            Summary::Record(all) => all.iter().any(|(_, s)| s.needs_last()),
        }
    }

    fn value(&self, first: &Bucket, last: &Bucket, count: usize) -> R<Value> {
        Ok(match self {
            Summary::Count => Value::len(count),
            Summary::Row { last: at_end, path } => {
                let row = match at_end {
                    true if last.count > 1 => &last.last,
                    true => &last.first,
                    false => &first.first,
                };
                path.iter().try_fold(row.clone(), |v, k| {
                    R::Ok(paths::step(v, k, false)?.unwrap_or(Value::Null))
                })?
            }
            Summary::Record(all) => {
                let mut o = Obj::new();
                for (k, s) in all {
                    o.set(k.clone(), s.value(first, last, count)?);
                }
                Value::obj(o)
            }
        })
    }
}

/// `first` or `.[0]` is false, `last` or `.[-1]` is true.
fn endpoint(p: &Program, id: Id) -> Option<bool> {
    match p.node(id) {
        Node::Call(Op::First, args) if args.is_empty() => Some(false),
        Node::Call(Op::Last, args) if args.is_empty() => Some(true),
        Node::Index {
            key: Value::Int(0), ..
        } => Some(false),
        _ => index(p, id).filter(|i| *i == -1).map(|_| true),
    }
}

fn index(p: &Program, id: Id) -> Option<i64> {
    match p.node(id) {
        Node::Index { key, .. } => {
            let f = key
                .as_f64()
                .filter(|f| f.fract() == 0.0 && f.abs() < 1e15)?;
            Some(f as i64)
        }
        _ => None,
    }
}

pub enum Plan {
    /// The query needs the whole array before it may start.
    Hold,
    /// The query needs the whole array, but a top-level array can still arrive row by row.
    Collect,
    Best {
        by: Option<Id>,
        last: bool,
        rule: Rule,
    },
    Groups {
        by: Id,
        /// `None` counts the groups.
        each: Option<Summary>,
    },
    Reduce(Id),
    Count {
        /// The keys of a sort, which still run and can fail.
        check: Option<Id>,
    },
    Nth(usize),
    Last,
    Map(Vec<Id>),
    MapCount(Vec<Id>),
}

impl Plan {
    /// The fold for the first steps of the query, and the steps after it.
    fn new(p: &Program) -> (Plan, Vec<Id>) {
        // A syntax error anywhere in the array has to come before side effects.
        let all = steps(p, p.root);
        let Some((first, rest)) = all.split_first() else {
            return (Plan::Hold, vec![]);
        };
        if p.nodes.iter().any(Node::has_effects) {
            return (Plan::Hold, vec![]);
        }
        let done = |plan, used: usize| (plan, all[used..].to_vec());
        let next = rest.first().copied();
        let counted = next.is_some_and(|id| is_length(p, id));
        match p.node(*first) {
            Node::Call(op, args) => {
                let by = args.first().copied();
                let last = next.and_then(|id| endpoint(p, id));
                match (op, by) {
                    (Op::Length, _) => return done(Plan::Count { check: None }, 1),
                    (Op::Min | Op::MinBy | Op::Max | Op::MaxBy, _) => {
                        let last = matches!(op, Op::Max | Op::MaxBy);
                        let rule = Rule::Relation;
                        return done(Plan::Best { by, last, rule }, 1);
                    }
                    // Sorting keeps the length, but its keys still run once per row.
                    (Op::Sort | Op::SortBy, _) => match last {
                        _ if counted => return done(Plan::Count { check: by }, 2),
                        Some(last) => {
                            let rule = Rule::Total;
                            return done(Plan::Best { by, last, rule }, 2);
                        }
                        None => return (Plan::Collect, vec![]),
                    },
                    (Op::UniqueBy, Some(by)) => {
                        let each = Some(Summary::Row {
                            last: false,
                            path: vec![],
                        });
                        return done(Plan::Groups { by, each }, 1);
                    }
                    (Op::GroupBy, Some(by)) => {
                        if counted {
                            return done(Plan::Groups { by, each: None }, 2);
                        }
                        if let Some(Node::Call(Op::Map, args)) = next.map(|id| p.node(id))
                            && let Some(s) = Summary::new(p, args[0])
                        {
                            return done(Plan::Groups { by, each: Some(s) }, 2);
                        }
                        return (Plan::Collect, vec![]);
                    }
                    (Op::First, None) => return done(Plan::Nth(0), 1),
                    (Op::Last, None) => return done(Plan::Last, 1),
                    _ => {}
                }
            }
            Node::Reduce { expr, init, .. } => {
                // Only a constant may be made before the array is complete.
                let constant = match p.node(*init) {
                    Node::Literal(_) | Node::Global(_) | Node::Array(None) => true,
                    Node::Object(e) => e.is_empty(),
                    _ => false,
                };
                let source = steps(p, *expr);
                if constant
                    && matches!(source[..], [a] if matches!(p.node(a), Node::Iterate { .. }))
                {
                    return done(Plan::Reduce(*first), 1);
                }
            }
            Node::Index { .. } => match index(p, *first) {
                Some(-1) => return done(Plan::Last, 1),
                Some(i @ 0..) => return done(Plan::Nth(i as usize), 1),
                _ => {}
            },
            _ => {}
        }
        // `map(f)` or `[.[] | f]`.
        let each = match p.node(*first) {
            Node::Call(Op::Map, args) => steps(p, args[0]),
            Node::Array(Some(body)) => {
                let mut inner = steps(p, *body);
                if !matches!(
                    inner.first().map(|id| p.node(*id)),
                    Some(Node::Iterate { .. })
                ) {
                    return (Plan::Hold, vec![]);
                }
                inner.remove(0);
                if inner.is_empty() && !counted {
                    return (Plan::Hold, vec![]);
                }
                inner
            }
            _ => return (Plan::Hold, vec![]),
        };
        match (counted, each.is_empty()) {
            (true, true) => done(Plan::Count { check: None }, 2),
            (true, false) => done(Plan::MapCount(each), 2),
            _ => done(Plan::Map(each), 1),
        }
    }
}

struct Bucket {
    key: Value,
    first: Value,
    last: Value,
    count: usize,
    /// The input position of `last`.
    at: usize,
}

/// Groups by key. Repeated scalar keys are found by their spelling; strings have their own table,
/// so the text "null" stays apart from a missing member.
#[derive(Default)]
struct Groups {
    buckets: Vec<Bucket>,
    rows: usize,
    strings: HashMap<Box<[u8]>, usize>,
    scalars: HashMap<Box<[u8]>, usize>,
}

impl Groups {
    /// The bucket that holds this key already.
    fn existing(&mut self, key: &Value) -> Option<usize> {
        let Value::Arr(items) = key else {
            return None;
        };
        let mut text = vec![];
        let table = match &items[..] {
            [] => &mut self.scalars,
            [Value::Str(s)] => {
                text.extend_from_slice(s.as_bytes());
                &mut self.strings
            }
            [v] if !v.is_container() && !v.as_f64().is_some_and(f64::is_nan) => {
                // A computed number never shares a literal's spelling.
                if matches!(v, Value::Num(_)) {
                    text.push(b'+');
                }
                match v {
                    Value::Lit(l) => text.extend_from_slice(l.text.as_bytes()),
                    v => crate::write::compact(&mut text, v),
                }
                &mut self.scalars
            }
            _ => return None,
        };
        if let Some(i) = table.get(&text[..]) {
            return Some(*i);
        }
        table.insert(text.into(), self.buckets.len());
        None
    }

    fn add(&mut self, key: Value, row: Value, each: Option<&Summary>) {
        self.rows += 1;
        let at = self.rows;
        if let Some(i) = self.existing(&key) {
            let b = &mut self.buckets[i];
            b.count += 1;
            if each.is_some_and(Summary::needs_last) {
                b.last = row;
                b.at = at;
            }
            return;
        }
        let first = match each {
            None | Some(Summary::Count) => Value::Null,
            _ => row,
        };
        self.buckets.push(Bucket {
            key,
            first,
            last: Value::Null,
            count: 1,
            at,
        });
    }

    /// Sorts the groups and joins those whose keys differ only in spelling.
    fn finish(mut self, each: Option<&Summary>) -> R<Value> {
        self.buckets
            .sort_by(|a, b| value::cmp(&a.key, &b.key, Rule::Total));
        let mut out = vec![];
        let mut n = 0;
        for run in self.buckets.chunk_by(|a, b| value::eq(&a.key, &b.key)) {
            n += 1;
            let (Some(each), Some(latest)) = (each, run.iter().max_by_key(|b| b.at)) else {
                continue;
            };
            let count = run.iter().map(|b| b.count).sum();
            out.push(each.value(&run[0], latest, count)?);
        }
        Ok(match each {
            None => Value::len(n),
            Some(_) => Value::arr(out),
        })
    }
}

/// A fold in progress.
pub struct Fold {
    pub plan: Plan,
    pub tail: Vec<Id>,
    /// Reads a row's part from the text when it is simple enough.
    pub row: Option<FastPlan>,
    pub slots: Vec<Span>,
    keys: Keys,
    count: usize,
    held: Vec<Value>,
    /// The text of the last row.
    last: Vec<u8>,
    groups: Groups,
    acc: Option<(Value, Growth)>,
    /// The first failure waits until the array ends, because a syntax error replaces it.
    failed: Option<Exc>,
}

impl Fold {
    pub fn new(p: &Program) -> Fold {
        let (plan, tail) = Plan::new(p);
        let f = Format {
            compact: false,
            sorted: false,
            style: Style::Json,
            ..Format::default()
        };
        let row = match &plan {
            Plan::Map(ids) => FastPlan::of(p, ids, &f, None, false)
                .filter(|r| matches!(r.emit, Emit::Field(_) | Emit::Whole) || r.pred.is_some()),
            Plan::MapCount(ids) => FastPlan::of(p, ids, &f, None, false).filter(|r| {
                !matches!(
                    r.emit,
                    Emit::Pair(..)
                        | Emit::Template { .. }
                        | Emit::Arith { .. }
                        | Emit::Op(_, Op::AsciiDowncase | Op::AsciiUpcase | Op::Length)
                )
            }),
            Plan::Groups { by, each } if !each.as_ref().is_some_and(Summary::needs_last) => {
                FastPlan::new(p, *by, &f).filter(FastPlan::is_plain_field)
            }
            _ => None,
        };
        let slots = vec![Span::default(); row.as_ref().map_or(0, |r| r.slots)];
        Fold {
            plan,
            tail,
            row,
            slots,
            keys: Keys::new(),
            count: 0,
            held: vec![],
            last: vec![],
            groups: Groups::default(),
            acc: None,
            failed: None,
        }
    }

    /// Whether the query must wait for the whole array and then runs on it.
    pub fn is_whole(&self) -> bool {
        matches!(self.plan, Plan::Hold | Plan::Collect)
    }

    /// Whether the next row is only counted, so that checking its text is enough.
    pub fn only_checks(&self) -> bool {
        self.failed.is_none()
            && match self.plan {
                Plan::Count { check: None } => true,
                Plan::Nth(n) => self.count != n,
                _ => false,
            }
    }

    /// How many rows wait for the end of the array.
    pub fn held(&self) -> usize {
        self.held.len()
    }

    pub fn keeps_text(&self) -> bool {
        self.failed.is_none() && matches!(self.plan, Plan::Last)
    }

    pub fn skip(&mut self) {
        self.count += 1;
    }

    pub fn keep_text(&mut self, d: &[u8]) {
        self.last.clear();
        self.last.extend_from_slice(d);
        self.held.clear();
        self.count += 1;
    }

    /// Folds the object at `at` without building it; answers its end.
    pub fn scan(&mut self, dup: &mut crate::fast::scan::Dup, d: &[u8], at: usize) -> Option<usize> {
        let row = self.row.as_ref()?;
        if self.failed.is_some() || d[at] != b'{' {
            return None;
        }
        let s = Scratch {
            slots: &mut self.slots,
            dup,
        };
        let mut st = WALK;
        if matches!(self.plan, Plan::Groups { .. }) {
            // Only a group that exists already; a new one needs its first row.
            let Emit::Field(slot) = row.emit else {
                return None;
            };
            let end = walk_trie(d, at, row, 0, 1, Track::Ignore, s.slots, &mut st, s.dup)?;
            let i = if st.present >> slot & 1 == 0 {
                self.groups.scalars.get(&b"null"[..])
            } else if st.plain >> slot & 1 == 0 {
                None
            } else {
                let at = s.slots[slot];
                match d[at.start] {
                    b'"' => self.groups.strings.get(at.body(d)),
                    c if is_number(c) || matches!(c, b'n' | b't' | b'f') => {
                        self.groups.scalars.get(at.of(d))
                    }
                    _ => None,
                }
            };
            self.groups.buckets[*i?].count += 1;
            self.groups.rows += 1;
            return Some(end);
        }
        let (end, keep) = row.matches(d, at, 0, row.track, s.slots, &mut st, s.dup)?;
        if !keep {
            return Some(end);
        }
        if matches!(self.plan, Plan::MapCount(_)) {
            self.count += 1;
            return Some(end);
        }
        let text = match row.emit {
            Emit::Field(slot) if st.present >> slot & 1 == 0 => {
                self.held.push(Value::Null);
                return Some(end);
            }
            Emit::Field(slot) => s.slots[slot].of(d),
            Emit::Whole => &d[at..end],
            // The test only spares building the rows that fail it.
            _ => return None,
        };
        let (v, _) = json::parse_doc(text, true, &mut self.keys).ok()?;
        self.held.push(v);
        Some(end)
    }

    pub fn feed(&mut self, run: &Run, v: Value) {
        if self.failed.is_some() {
            return;
        }
        if let Err(e) = self.add(run, v) {
            self.reset();
            self.failed = Some(e);
        }
    }

    fn add(&mut self, run: &Run, v: Value) -> R {
        let key = |id: Id, v: &Value| run.collect(id, &None, v.clone()).map(Value::arr);
        match &self.plan {
            Plan::Hold | Plan::Collect => self.held.push(v),
            Plan::Best { by, last, rule } => {
                let k = by.map_or(Ok(Value::Null), |id| key(id, &v))?;
                if let Some(best) = self.groups.buckets.first() {
                    let o = match by {
                        None => value::cmp(&v, &best.first, *rule),
                        Some(_) => value::cmp(&k, &best.key, *rule),
                    };
                    // A tie keeps the earlier minimum and the later maximum.
                    if (o == Ordering::Less) == *last {
                        return Ok(());
                    }
                }
                self.groups.buckets.clear();
                self.groups.add(
                    k,
                    v,
                    Some(&Summary::Row {
                        last: false,
                        path: vec![],
                    }),
                );
                self.groups.scalars.clear();
                self.groups.strings.clear();
            }
            Plan::Groups { by, each } => {
                let k = key(*by, &v)?;
                self.groups.add(k, v, each.as_ref());
            }
            Plan::Reduce(id) => {
                let (acc, growth) = match &mut self.acc {
                    Some(a) => a,
                    none => none.insert((run.reduce_start(*id)?, Growth::new(run))),
                };
                run.reduce_row(*id, acc, v)?;
                growth.step(acc)?;
            }
            Plan::Count { check } => {
                if let Some(id) = check {
                    run.count(*id, &None, v)?;
                }
                self.count += 1;
            }
            Plan::Last => {
                self.last.clear();
                self.held.clear();
                self.held.push(v);
                self.count += 1;
            }
            Plan::Nth(n) => {
                if self.count == *n {
                    self.held.push(v);
                }
                self.count += 1;
            }
            Plan::Map(ids) => {
                let held = &mut self.held;
                run.pipe(ids, v, &mut |v| {
                    held.push(v);
                    Ok(())
                })?;
            }
            Plan::MapCount(ids) => {
                let mut n = 0;
                run.pipe(ids, v, &mut |_| {
                    n += 1;
                    Ok(())
                })?;
                self.count += n;
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.count = 0;
        self.held.clear();
        self.last.clear();
        self.groups = Groups::default();
        self.acc = None;
    }

    /// The folded value, leaving an empty fold for the next array.
    pub fn finish(&mut self, run: &Run) -> R<Value> {
        if let Some(e) = self.failed.take() {
            return Err(e);
        }
        let r = self.result(run);
        self.reset();
        r
    }

    fn result(&mut self, run: &Run) -> R<Value> {
        Ok(match &self.plan {
            Plan::Hold | Plan::Collect | Plan::Map(_) => Value::arr(std::mem::take(&mut self.held)),
            Plan::Best { .. } => {
                let best = self.groups.buckets.pop();
                best.map_or(Value::Null, |b| b.first)
            }
            Plan::Groups { each, .. } => std::mem::take(&mut self.groups).finish(each.as_ref())?,
            Plan::Reduce(id) => match self.acc.take() {
                Some((v, growth)) => {
                    growth.end(&v)?;
                    v
                }
                None => run.reduce_start(*id)?,
            },
            Plan::Count { .. } | Plan::MapCount(_) => Value::len(self.count),
            Plan::Nth(_) | Plan::Last => match self.held.pop() {
                Some(v) => v,
                None if self.last.is_empty() => Value::Null,
                None => match json::parse_doc(&self.last, true, &mut self.keys) {
                    Ok((v, _)) => v,
                    Err(_) => Value::Null,
                },
            },
        })
    }
}
