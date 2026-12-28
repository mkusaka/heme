//! `apps/bjq/plan/ordered.blood`.
use crate::*;

/// An endpoint query needs one candidate, not a sorted permutation. A
/// group summary needs the key, count, and the endpoints it actually reads.
/// Anything observing an entire group stays with the regular evaluator.
#[derive(Clone, Copy, Debug)]
pub(crate) enum End {
    First,
    Last,
}

#[derive(Debug)]
pub(crate) enum Summary {
    Count,
    Row { which: End, steps: Vec<PathStep> },
    Record(Vec<SummaryField>),
}
impl rt::deep::Hollow for Summary {
    #[inline]
    fn hollow() -> Summary {
        Summary::Count
    }
}
impl rt::deep::Deep for Summary {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            Summary::Record(y0_0) => !y0_0.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Summary>>) {
        match self {
            Summary::Record(y0_0) => {
                for x1 in (*y0_0).iter_mut() {
                    rt::deep::free_one(&mut (*x1).read, todo);
                }
            }
            _ => {}
        }
    }
}
impl Drop for Summary {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}

#[derive(Debug)]
pub(crate) struct SummaryField {
    pub(crate) name: Str,
    pub(crate) read: Summary,
}

pub(crate) fn endpoint(ast: &Ast, id: NodeId) -> Option<End> {
    match &ast.nodes[id.raw as usize] {
        Node::Call {
            op: Builtin::First,
            arg: None,
        } => Some(End::First),
        Node::Call {
            op: Builtin::Last,
            arg: None,
        } => Some(End::Last),
        Node::Index { index, .. } => {
            if *index == 0 {
                Some(End::First)
            } else if *index == -1 {
                Some(End::Last)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(crate) fn summary_of(ast: &Ast, id: NodeId) -> Option<Summary> {
    if is_length_call(ast, id) {
        return Some(Summary::Count);
    }
    if let Node::Object(entries) = &ast.nodes[id.raw as usize] {
        let mut fields: Vec<SummaryField> = Vec::new();
        for e in entries.iter() {
            let Key::Name(text) = &e.key else {
                return None;
            };
            let Some(read) = summary_of(ast, e.value) else {
                return None;
            };
            fields.push_grown(SummaryField {
                name: rt::owned(&text),
                read,
            });
        }
        return Some(Summary::Record(fields));
    }
    let parts = flatten_forward(ast, id);
    if parts.is_empty() {
        return None;
    }
    let Some(which) = endpoint(ast, parts[0]) else {
        return None;
    };
    let mut steps: Vec<PathStep> = Vec::new();
    for i in 1..parts.len() as u64 {
        let Some(pair) = simple_step(ast, parts[i as usize]) else {
            return None;
        };
        let (step, optional) = pair;
        if optional {
            return None;
        }
        steps.push_grown(step);
    }
    Some(Summary::Row { which, steps })
}

pub(crate) fn order_plan(
    ast: &Ast,
    steps: &Vec<NodeId>,
    at: u64,
    op: Builtin,
    arg: Option<NodeId>,
) -> SlurpPlan {
    if matches!(
        op,
        Builtin::Min | Builtin::Max | Builtin::MinBy | Builtin::MaxBy
    ) {
        let which = if matches!(op, Builtin::Min | Builtin::MinBy) {
            End::First
        } else {
            End::Last
        };
        return SlurpPlan::Best {
            arg,
            which,
            rule: OrderRule::Relation,
            tail: copy_prefix_nodes(steps, at),
        };
    }
    if matches!(op, Builtin::Sort | Builtin::SortBy) {
        // Sorting preserves length. Keys must still run once per row;
        // an empty key keeps the row and a key error still fails the sort.
        if at != 0 && is_length_call(ast, steps[(at - 1) as usize]) {
            return SlurpPlan::Count {
                validate: arg,
                tail: copy_prefix_nodes(steps, at - 1),
            };
        }
        if at != 0
            && let Some(which) = endpoint(ast, steps[(at - 1) as usize])
        {
            return SlurpPlan::Best {
                arg,
                which,
                rule: OrderRule::Total,
                tail: copy_prefix_nodes(steps, at - 1),
            };
        }
        return SlurpPlan::Collect;
    }
    let Some(key) = arg else {
        return SlurpPlan::Collect;
    };
    if matches!(op, Builtin::UniqueBy) {
        return SlurpPlan::Groups {
            key,
            project: Some(Summary::Row {
                which: End::First,
                steps: Vec::new(),
            }),
            tail: copy_prefix_nodes(steps, at),
        };
    }
    if at != 0 {
        let next = steps[(at - 1) as usize];
        if is_length_call(ast, next) {
            return SlurpPlan::Groups {
                key,
                project: None,
                tail: copy_prefix_nodes(steps, at - 1),
            };
        }
        if let Node::Call {
            op: Builtin::Map,
            arg: Some(filter),
        } = &ast.nodes[next.raw as usize]
            && let Some(project) = summary_of(ast, *filter)
        {
            return SlurpPlan::Groups {
                key,
                project: Some(project),
                tail: copy_prefix_nodes(steps, at - 1),
            };
        }
    }
    SlurpPlan::Collect
}

#[derive(Debug)]
pub(crate) struct Bucket {
    pub(crate) key: Value,
    pub(crate) first: Value,
    pub(crate) last: Value,
    pub(crate) count: u64,
    pub(crate) position: u64,
}

#[derive(Debug)]
pub(crate) struct Ordered {
    pub(crate) buckets: Vec<Bucket>,
    pub(crate) rows: u64,
    pub(crate) strings: Map<Str, u64>,
    pub(crate) scalars: Map<Str, u64>,
}

pub(crate) fn ordered_new() -> Ordered {
    Ordered {
        buckets: Vec::new(),
        strings: rt::Map::<Str, u64>::new(),
        scalars: rt::Map::<Str, u64>::new(),
        rows: 0,
    }
}

/// A tie keeps the earlier minimum and the later maximum. Only sort
/// endpoints use the total ordering; min/max use jq's `<` relation.
pub(crate) fn prefer_row(candidate: &Value, best: &Value, which: End, rule: OrderRule) -> bool {
    matches!(value_cmp_at(candidate, best, 0, rule), Ordering::Less) == matches!(which, End::First)
}

pub(crate) fn best_row(
    ast: &mut Ast,
    arg: Option<NodeId>,
    which: End,
    rule: OrderRule,
    row: Value,
    acc: &mut Ordered,
) -> Result<(), Fault> {
    let key = match arg {
        Some(id) => eval_key_list(ast, id, &row)?,
        None => Value::Null,
    };
    if !acc.buckets.is_empty() {
        let best = &acc.buckets[0];
        let better = if matches!(arg, None) {
            prefer_row(&row, &best.first, which, rule)
        } else {
            prefer_row(&key, &best.key, which, rule)
        };
        if !better {
            return Ok(());
        }
        acc.buckets.truncate(0);
    }
    acc.buckets.push_grown(Bucket {
        key,
        first: row,
        last: Value::Null,
        count: 1,
        position: 0,
    });
    Ok(())
}

pub(crate) fn needs_last(project: &Summary) -> bool {
    match project {
        Summary::Count => false,
        Summary::Row { which, .. } => matches!(*which, End::Last),
        Summary::Record(fields) => 'find_3: {
            for field in fields.iter() {
                if needs_last(&field.read) {
                    break 'find_3 true;
                }
            }
            false
        }
    }
}

/// Share repeated scalar keys by spelling. Keep strings in their own
/// table so a field value like "null" is distinct from a missing field.
/// jq compares numeric values, not spellings: final ordering still
/// coalesces 1, 1.0 and 1e0. NaN does not even equal itself.
pub(crate) fn bucket_slot(table: &mut Map<Str, u64>, key: &str, next: u64) -> Option<u64> {
    if let Some(i) = table.lookup_str(key) {
        return Some(i);
    }
    table.insert_str_view(key, next);
    None
}

pub(crate) fn existing_group(acc: &mut Ordered, key: &Value) -> Option<u64> {
    let Value::List(items) = key else {
        return None;
    };
    let next = acc.buckets.len() as u64;
    if items.is_empty() {
        return bucket_slot(&mut acc.scalars, "", next);
    }
    if items.len() != 1 {
        return None;
    }
    match &items[0] {
        Value::Str(text) => bucket_slot(&mut acc.strings, text, next),
        Value::Null => bucket_slot(&mut acc.scalars, "null", next),
        Value::Bool(value) => bucket_slot(
            &mut acc.scalars,
            if *value { "true" } else { "false" },
            next,
        ),
        Value::Number(n) => {
            if is_nan_text(&n.text) {
                None
            } else {
                bucket_slot(&mut acc.scalars, &n.text, next)
            }
        }
        _ => None,
    }
}

pub(crate) fn group_row(
    ast: &mut Ast,
    by: NodeId,
    project: &Option<Summary>,
    row: Value,
    acc: &mut Ordered,
) -> Result<(), Fault> {
    let key = eval_key_list(ast, by, &row)?;
    acc.rows += 1;
    if let Some(i) = existing_group(acc, &key) {
        acc.buckets[i as usize].count += 1;
        if let Some(shape) = project
            && needs_last(shape)
        {
            acc.buckets[i as usize].last = row;
            acc.buckets[i as usize].position = acc.rows;
        }
        return Ok(());
    }
    let first = if matches!(project, None | Some(Summary::Count)) {
        Value::Null
    } else {
        row
    };
    acc.buckets.push_grown(Bucket {
        key,
        first,
        last: Value::Null,
        count: 1,
        position: acc.rows,
    });
    Ok(())
}

pub(crate) fn summary_value(
    shape: &Summary,
    first: &Bucket,
    last: &Bucket,
    count: u64,
) -> Result<Value, Fault> {
    match shape {
        Summary::Count => Ok(number_of(count as f64)),
        Summary::Row {
            which: End::First,
            steps,
        } => path_value(&first.first, steps, 0),
        Summary::Row {
            which: End::Last,
            steps,
        } => {
            if last.count == 1 {
                path_value(&last.first, steps, 0)
            } else {
                path_value(&last.last, steps, 0)
            }
        }
        Summary::Record(fields) => {
            let mut obj = ObjAccum::new();
            for f in fields.iter() {
                obj.set(&f.name, summary_value(&f.read, first, last, count)?);
            }
            Ok(obj.into_value())
        }
    }
}

pub(crate) fn ordered_groups(acc: &Ordered, project: &Option<Summary>) -> Result<Value, Fault> {
    let mut ids = natural_order(acc.buckets.len() as u64);
    rt::sure(rt::vec_::sort_by(
        &mut ids,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            let c = value_cmp(&acc.buckets[a as usize].key, &acc.buckets[b as usize].key);
            if matches!(c, Ordering::Equal) {
                Ok(a.cmp(&b))
            } else {
                Ok(c)
            }
        },
    ));
    let mut out = Vec::new();
    let mut i = 0u64;
    let mut groups = 0u64;
    while i < ids.len() as u64 {
        let first = ids[i as usize];
        // A later repetition of the first spelling can follow the
        // final spelling. Select the last row by input position.
        let mut latest = first;
        let mut count = acc.buckets[first as usize].count;
        i += 1;
        while i < ids.len() as u64
            && value_eq(
                &acc.buckets[ids[(i - 1) as usize] as usize].key,
                &acc.buckets[ids[i as usize] as usize].key,
            )
        {
            if acc.buckets[ids[i as usize] as usize].position
                > acc.buckets[latest as usize].position
            {
                latest = ids[i as usize];
            }
            count += acc.buckets[ids[i as usize] as usize].count;
            i += 1;
        }
        if let Some(shape) = project {
            out.push_grown(summary_value(
                shape,
                &acc.buckets[first as usize],
                &acc.buckets[latest as usize],
                count,
            )?);
        }
        groups += 1;
    }
    if matches!(project, None) {
        Ok(number_of(groups as f64))
    } else {
        Ok(list_of(out))
    }
}
