//! `apps/bjq/plan/projection.blood`.
use crate::*;

/// In `.foo[k][j]` jq runs j before k, both against the *original* input,
/// then looks up the chosen keys in the opposite order. A frame is needed
/// only for siblings (all but the first answer from a key generator). Keep
/// the spine in a vector: its length is independent of the host stack.
#[derive(Clone, Debug)]
pub(crate) enum Projection {
    At { step: PathStep, optional: bool },
    Each(bool),
}

#[derive(Debug)]
pub(crate) struct Selection {
    pub(crate) target: NodeId,
    pub(crate) rev: Vec<Projection>,
}

/// Appends the keys one bracket names and answers the fault that ended them.
pub(crate) fn bracket_choices(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    choices: &mut Vec<Projection>,
) -> Option<HeldFault> {
    match ast.nodes[id.raw as usize] {
        Node::DynIndex { key, optional, .. } => {
            let mut keys = Vec::new();
            let held = eval_held(ast, key, input, &mut keys);
            for i in 0..keys.len() as u64 {
                choices.push_grown(Projection::At {
                    step: dynamic_step(&keys[i as usize]),
                    optional,
                });
            }
            held
        }
        Node::DynSlice {
            from, to, optional, ..
        } => {
            let mut starts = Vec::new();
            let end_2__ = {
                let mut held: Option<HeldFault> = match from {
                    Some(f) => eval_held(ast, f, input, &mut starts),
                    None => {
                        starts.push_grown(Value::Null);
                        None
                    }
                };
                let end_3__ = 'defer_3: {
                    for i in 0..starts.len() as u64 {
                        let mut ends = Vec::new();
                        let end_5__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_5: {
                            rt::Flow::Value({
                                let failed: Option<HeldFault> = match to {
                                    Some(t) => eval_held(ast, t, input, &mut ends),
                                    None => {
                                        ends.push_grown(Value::Null);
                                        None
                                    }
                                };
                                for j in 0..ends.len() as u64 {
                                    choices.push_grown(slice_projection(
                                        clone_value(&starts[i as usize]),
                                        clone_value(&ends[j as usize]),
                                        optional,
                                    ));
                                }
                                if matches!(failed, Some(_)) {
                                    break 'defer_5 rt::Flow::Return(failed);
                                }
                            })
                        };
                        drain_buf_iter(&mut ends);
                        match end_5__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_3 v,
                        }
                    }
                    std::mem::replace(&mut held, None)
                };
                drop_held_fault(&mut held);
                end_3__
            };
            drain_buf_iter(&mut starts);
            end_2__
        }
        _ => None,
    }
}

pub(crate) fn slice_projection(start: Value, end: Value, optional: bool) -> Projection {
    let mut obj = ObjAccum::new();
    obj.set("start", start);
    obj.set("end", end);
    Projection::At {
        step: dynamic_step(&obj.into_value()),
        optional,
    }
}

/// Peel static suffixes too: `[$k].field[$k].field...` alternates two shapes
/// in the AST, yet is one chain and must never recurse once per bracket.
/// A bracket that faults ends the chains there, leaving the fault in `held`.
pub(crate) fn selections(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    held: &mut Option<HeldFault>,
) -> Vec<Selection> {
    let mut ready: Vec<Selection> = Vec::new();
    let mut pending = vec![Selection {
        target: id,
        rev: Vec::new(),
    }];
    while !pending.is_empty() {
        let current = pending.pop().expect("pop of an empty buffer");
        let mut target = current.target;
        let mut rev = current.rev;
        loop {
            match ast.nodes[target.raw as usize] {
                Node::Pipe { left, right } => {
                    match &ast.nodes[right.raw as usize] {
                        Node::Iterate(optional) => rev.push_grown(Projection::Each(*optional)),
                        _ => {
                            let Some(pair) = simple_step(ast, right) else {
                                break;
                            };
                            let (step, optional) = pair;
                            rev.push_grown(Projection::At { step, optional });
                        }
                    }
                    target = left;
                }
                Node::DynIndex { target: next, .. } | Node::DynSlice { target: next, .. } => {
                    let mut choices: Vec<Projection> = Vec::new();
                    let failed = bracket_choices(ast, target, input, &mut choices);
                    if matches!(failed, Some(_)) {
                        pending.truncate(0);
                        drop_held_fault(held);
                        *held = failed;
                    }
                    if choices.is_empty() {
                        break;
                    }
                    while choices.len() > 1 {
                        let mut branch = rt::clone_vec(&rev);
                        branch.push_grown(choices.pop().expect("pop of an empty buffer"));
                        pending.push_grown(Selection {
                            target: next,
                            rev: branch,
                        });
                    }
                    rev.push_grown(choices.pop().expect("pop of an empty buffer"));
                    target = next;
                    continue;
                }
                _ => break,
            }
        }
        if !matches!(
            ast.nodes[target.raw as usize],
            Node::DynIndex { .. } | Node::DynSlice { .. }
        ) {
            ready.push_grown(Selection { target, rev });
        }
    }
    ready
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BorrowStep {
    Hit(u64),
    Null,
    Skip,
    Tail,
    Each,
}

/// Classifies one projection step against a borrowed container without cloning it.
pub(crate) fn classify_borrow_step(v: &Value, proj: &Projection) -> Result<BorrowStep, Fault> {
    match proj {
        Projection::Each(optional) => match v {
            Value::List(_) | Value::Object(_) => Ok(BorrowStep::Each),
            _ => {
                if *optional {
                    Ok(BorrowStep::Skip)
                } else {
                    fail_iterate(v)?;
                    Ok(BorrowStep::Skip)
                }
            }
        },
        Projection::At { step, optional } => {
            let hit = match path_lookup_step(v, step) {
                Ok(v) => v,
                Err(err) => {
                    if *optional {
                        return Ok(BorrowStep::Skip);
                    } else {
                        return Err(err);
                    }
                }
            };
            match hit {
                PathLookup::Hit(i) => Ok(BorrowStep::Hit(i)),
                PathLookup::Miss => Ok(BorrowStep::Null),
                PathLookup::Tail => Ok(BorrowStep::Tail),
            }
        }
    }
}

/// Applies `rev[at - 1]` down to `rev[0]` to an owned value without cloning or tracking paths.
pub(crate) fn project_owned(
    value: Value,
    rev: &[Projection],
    at: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut vals = vec![value];
    let end_10__ = 'defer_10: {
        let mut ats: Vec<u64> = vec![at];
        while !vals.is_empty() {
            let mut node = vals.pop().expect("pop of an empty buffer");
            let mut i = ats.pop().expect("pop of an empty buffer");
            loop {
                if i == 0 {
                    out.push_grown(node);
                    break;
                }
                match &rev[(i - 1) as usize] {
                    Projection::At { step, optional } => {
                        let child = match read_child(node, step) {
                            Ok(v) => v,
                            Err(err) => {
                                if !*optional {
                                    break 'defer_10 Err(err);
                                }
                                break;
                            }
                        };
                        node = child;
                    }
                    Projection::Each(optional) => {
                        if !*optional {
                            if let Err(err) = fail_iterate(&node) {
                                drop_value_iter(node);
                                break 'defer_10 Err(err);
                            }
                        }
                        match &mut node {
                            Value::List(items) => {
                                let mut items = rt::deep::take(items);
                                {
                                    while !items.is_empty() {
                                        vals.push_grown(
                                            items.pop().expect("pop of an empty buffer"),
                                        );
                                        ats.push_grown(i - 1);
                                    }
                                }
                            }
                            Value::Object(obj) => {
                                let obj = rt::deep::take(obj);
                                let mut vs = obj.values;
                                while !vs.is_empty() {
                                    vals.push_grown(vs.pop().expect("pop of an empty buffer"));
                                    ats.push_grown(i - 1);
                                }
                            }
                            other => {
                                let other = rt::deep::take(other);
                                drop_value_iter(other)
                            }
                        }
                        break;
                    }
                }
                i -= 1;
            }
        }
        Ok(())
    };
    drain_buf_iter(&mut vals);
    end_10__
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BorrowFrame {
    pub(crate) cur: u64,
    pub(crate) end: u64,
    pub(crate) at: u64,
}

/// Borrows the child values slice of an object or list container.
pub(crate) fn container_values(v: &Value) -> Option<&[Value]> {
    match v {
        Value::Object(obj) => Some(&obj.values[..obj.values.len()]),
        Value::List(items) => Some(&items[..items.len()]),
        _ => None,
    }
}

/// Advances one borrowed projection step at `rev[at - 1]`, emitting leaves, null walks, and
/// slice/raw tails directly into `out` and returning a cursor frame when descending into `v`.
pub(crate) fn step_borrowed_deep(
    v: &Value,
    rev: &[Projection],
    at: u64,
    out: &mut Vec<Value>,
) -> Result<Option<BorrowFrame>, Fault> {
    if at == 0 {
        out.push_grown(clone_value(v));
        return Ok(None);
    }
    let proj = &rev[(at - 1) as usize];
    let next_at = at - 1;
    match classify_borrow_step(v, proj)? {
        BorrowStep::Hit(i) => Ok(Some(BorrowFrame {
            cur: i,
            end: i + 1,
            at: next_at,
        })),
        BorrowStep::Null => {
            project_owned(Value::Null, rev, next_at, out)?;
            Ok(None)
        }
        BorrowStep::Skip => Ok(None),
        BorrowStep::Tail => {
            if let Projection::At { step, optional } = proj {
                if let Some(next) = read_child_borrowed(v, step, *optional)? {
                    project_owned(next, rev, next_at, out)?;
                }
            }
            Ok(None)
        }
        BorrowStep::Each => {
            let Some(items) = container_values(v) else {
                return Ok(None);
            };
            if items.is_empty() {
                Ok(None)
            } else {
                Ok(Some(BorrowFrame {
                    cur: 0,
                    end: items.len() as u64,
                    at: next_at,
                }))
            }
        }
    }
}

/// Iterative borrowed fallback when a projection exceeds `FAST_WALK_DEPTH` steps.
/// Keeps one cursor frame per active depth (`O(start)` memory, independent of `.[]` fanout).
pub(crate) fn project_borrowed_deep(
    v: &Value,
    rev: &[Projection],
    start: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let Some(first) = step_borrowed_deep(v, rev, start, out)? else {
        return Ok(());
    };
    let Some(root_items) = container_values(v) else {
        return Ok(());
    };
    let mut slices: Vec<&[Value]> = vec![root_items];
    let mut frames: Vec<BorrowFrame> = vec![first];
    while !frames.is_empty() {
        let d = frames.len() as u64 - 1;
        let frame = frames[d as usize];
        if frame.cur >= frame.end {
            slices.truncate(d as usize);
            frames.truncate(d as usize);
            continue;
        }
        frames[d as usize].cur = frame.cur + 1;
        let top = slices[d as usize];
        if let Some(next) = step_borrowed_deep(&top[frame.cur as usize], rev, frame.at, out)? {
            if let Some(next_items) = container_values(&top[frame.cur as usize]) {
                slices.push_grown(next_items);
                frames.push_grown(next);
            }
        }
    }
    Ok(())
}

/// Walks `rev[at - 1]` down to `rev[0]` by borrow, cloning only each emitted leaf.
pub(crate) fn project_borrowed(
    v: &Value,
    rev: &[Projection],
    at: u64,
    rem: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if at == 0 {
        out.push_grown(clone_value(v));
        return Ok(());
    }
    if rem == 0 {
        project_borrowed_deep(v, rev, at, out)?;
        return Ok(());
    }
    let proj = &rev[(at - 1) as usize];
    match classify_borrow_step(v, proj)? {
        BorrowStep::Hit(i) => match v {
            Value::Object(obj) => {
                project_borrowed(&obj.values[i as usize], rev, at - 1, rem - 1, out)
            }
            Value::List(items) => project_borrowed(&items[i as usize], rev, at - 1, rem - 1, out),
            _ => project_borrowed(&Value::Null, rev, at - 1, rem - 1, out),
        },
        BorrowStep::Null => project_borrowed(&Value::Null, rev, at - 1, rem - 1, out),
        BorrowStep::Skip => Ok(()),
        BorrowStep::Tail => {
            if let Projection::At { step, optional } = proj {
                if let Some(next) = read_child_borrowed(v, step, *optional)? {
                    project_owned(next, rev, at - 1, out)?;
                }
            };
            Ok(())
        }
        BorrowStep::Each => match v {
            Value::List(items) => {
                {
                    for i in 0..items.len() as u64 {
                        project_borrowed(&items[i as usize], rev, at - 1, rem - 1, out)?;
                    }
                };
                Ok(())
            }
            Value::Object(obj) => {
                {
                    for i in 0..obj.values.len() as u64 {
                        project_borrowed(&obj.values[i as usize], rev, at - 1, rem - 1, out)?;
                    }
                };
                Ok(())
            }
            _ => Ok(()),
        },
    }
}

/// Projects `rev` directly from `target` without cloning intermediate containers when `target` is
/// a single borrowable root (`.`, a literal, a variable, or a leading field/index/slice/iterate).
pub(crate) fn project_borrowed_values(
    ast: &Ast,
    target: NodeId,
    rev: &[Projection],
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<bool, Fault> {
    let n = rev.len() as u64;
    match &ast.nodes[target.raw as usize] {
        Node::Identity => project_borrowed(input, rev, n, FAST_WALK_DEPTH, out)?,
        Node::Literal(value) => project_borrowed(value, rev, n, FAST_WALK_DEPTH, out)?,
        Node::Var(index) => {
            project_borrowed(
                &ast.vars[*index as usize].value,
                rev,
                n,
                FAST_WALK_DEPTH,
                out,
            )?;
        }
        Node::EnvVar { levels, slot } => {
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            project_borrowed(
                &ast.frames[fr as usize].vars[*slot as usize],
                rev,
                n,
                FAST_WALK_DEPTH,
                out,
            )?;
        }
        Node::Field { name, optional } => match input {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => project_borrowed(&obj.values[i as usize], rev, n, FAST_WALK_DEPTH, out)?,
                None => project_borrowed(&Value::Null, rev, n, FAST_WALK_DEPTH, out)?,
            },
            Value::Null => project_borrowed(&Value::Null, rev, n, FAST_WALK_DEPTH, out)?,
            _ => {
                if !*optional {
                    fail_field(input, name)?;
                }
            }
        },
        Node::Index { index, optional } => match input {
            Value::List(items) => match resolve_index(items.len() as u64, *index) {
                Some(i) => project_borrowed(&items[i as usize], rev, n, FAST_WALK_DEPTH, out)?,
                None => project_borrowed(&Value::Null, rev, n, FAST_WALK_DEPTH, out)?,
            },
            Value::Null => project_borrowed(&Value::Null, rev, n, FAST_WALK_DEPTH, out)?,
            _ => {
                if !*optional {
                    fail_index_i64(input, *index)?;
                }
            }
        },
        Node::Slice { from, to, optional } => {
            if let Some(next) = read_child_borrowed(input, &range_step(*from, *to), *optional)? {
                project_owned(next, rev, n, out)?;
            }
        }
        Node::Iterate(optional) => match input {
            Value::List(items) => {
                for i in 0..items.len() as u64 {
                    project_borrowed(&items[i as usize], rev, n, FAST_WALK_DEPTH, out)?;
                }
            }
            Value::Object(obj) => {
                for i in 0..obj.values.len() as u64 {
                    project_borrowed(&obj.values[i as usize], rev, n, FAST_WALK_DEPTH, out)?;
                }
            }
            _ => {
                if !*optional {
                    fail_iterate(input)?;
                }
            }
        },
        _ => return Ok(false),
    }
    Ok(true)
}

pub(crate) fn dynamic_into(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut held: Option<HeldFault> = None;
    let end_20__ = 'defer_20: {
        let chains = selections(ast, id, input, &mut held);
        for chain in chains.iter() {
            if match project_borrowed_values(ast, chain.target, &chain.rev, input, out) {
                Ok(v) => v,
                Err(e) => break 'defer_20 Err(e),
            } {
                continue;
            }
            let mut bases = Vec::new();
            let mut failed = eval_held(ast, chain.target, input, &mut bases);
            let end_22__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_22: {
                rt::Flow::Value({
                    let n = bases.len() as u64;
                    for i in 0..n / 2 {
                        bases.swap(i as usize, (n - 1 - i) as usize);
                    }
                    let rev = &chain.rev[..];
                    while !bases.is_empty() {
                        if let Err(err) = project_owned(
                            bases.pop().expect("pop of an empty buffer"),
                            rev,
                            rev.len() as u64,
                            out,
                        ) {
                            drain_buf_iter(&mut bases);
                            drop_held_fault(&mut failed);
                            failed = Some(hold_fault(ast, err));
                        }
                    }
                    match raise_held(ast, &mut failed) {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
                    };
                })
            };
            drop_held_fault(&mut failed);
            match end_22__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => break 'defer_20 v,
            }
        }
        raise_held(ast, &mut held)
    };
    drop_held_fault(&mut held);
    end_20__
}

pub(crate) fn project_rev_borrowed(
    v: &Value,
    path: &mut Vec<PathStep>,
    step: &PathStep,
    out: &mut Vec<Path>,
) -> Result<(), Fault> {
    match step {
        PathStep::Key(name) => {
            if matches!(v, Value::Object(_) | Value::Null) {
                path.push_grown(PathStep::Key(rt::owned(&name)));
                out.push_grown(Path {
                    steps: rt::clone_vec(path),
                });
                path.truncate(path.len() - 1);
                Ok(())
            } else {
                fail_field(v, name)
            }
        }
        PathStep::Idx { .. } | PathStep::NaN => {
            if matches!(v, Value::List(_) | Value::Null) {
                path.push_grown(step.clone());
                out.push_grown(Path {
                    steps: rt::clone_vec(path),
                });
                path.truncate(path.len() - 1);
                Ok(())
            } else {
                fail_index_step(v, step)
            }
        }
        PathStep::Range { start, end, raw } => {
            if matches!(v, Value::List(_) | Value::Str(_) | Value::Null) {
                path.push_grown(step.clone());
                out.push_grown(Path {
                    steps: rt::clone_vec(path),
                });
                path.truncate(path.len() - 1);
                Ok(())
            } else {
                fail_slice_raw(v, *start, *end, raw)
            }
        }
        PathStep::Raw(key) => {
            let res = raw_subscript(v, key)?;
            drop_value_iter(res);
            path.push_grown(step.clone());
            out.push_grown(Path {
                steps: rt::clone_vec(path),
            });
            path.truncate(path.len() - 1);
            Ok(())
        }
    }
}

pub(crate) fn walk_base_and_project_borrowed(
    v: &Value,
    steps: &[PathStep],
    at: u64,
    path: &mut Vec<PathStep>,
    step: &PathStep,
    out: &mut Vec<Path>,
) -> Result<(), Fault> {
    if at >= steps.len() as u64 {
        project_rev_borrowed(v, path, step, out)?;
        return Ok(());
    }
    if matches!(v, Value::Null) {
        let mut k = at;
        while k < steps.len() as u64 && !matches!(steps[k as usize], PathStep::Raw(_)) {
            k += 1;
        }
        if k >= steps.len() as u64 {
            project_rev_borrowed(&Value::Null, path, step, out)?;
            return Ok(());
        }
        if let PathStep::Raw(key) = &steps[k as usize] {
            let mut holder = vec![raw_subscript(&Value::Null, key)?];
            let end_26__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_26: {
                rt::Flow::Value({
                    match walk_base_and_project_borrowed(&holder[0], steps, k + 1, path, step, out)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_26 rt::Flow::Return(Err(e)),
                    };
                })
            };
            drain_buf_iter(&mut holder);
            match end_26__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        return Ok(());
    }
    match &steps[at as usize] {
        PathStep::Raw(key) => {
            let mut holder = vec![raw_subscript(v, key)?];
            let end_27__ =
                { walk_base_and_project_borrowed(&holder[0], steps, at + 1, path, step, out) };
            drain_buf_iter(&mut holder);
            end_27__
        }
        PathStep::Key(name) => {
            fail_field(v, name)?;
            match v {
                Value::Object(obj) => match json_obj_find_idx(obj, name) {
                    Some(pos) => walk_base_and_project_borrowed(
                        &obj.values[pos as usize],
                        steps,
                        at + 1,
                        path,
                        step,
                        out,
                    ),
                    None => {
                        walk_base_and_project_borrowed(&Value::Null, steps, at + 1, path, step, out)
                    }
                },
                _ => walk_base_and_project_borrowed(&Value::Null, steps, at + 1, path, step, out),
            }
        }
        PathStep::Idx { at: idx, .. } => {
            fail_index_step(v, &steps[at as usize])?;
            match v {
                Value::List(items) => match resolve_index(items.len() as u64, *idx) {
                    Some(pos) => walk_base_and_project_borrowed(
                        &items[pos as usize],
                        steps,
                        at + 1,
                        path,
                        step,
                        out,
                    ),
                    None => {
                        walk_base_and_project_borrowed(&Value::Null, steps, at + 1, path, step, out)
                    }
                },
                _ => walk_base_and_project_borrowed(&Value::Null, steps, at + 1, path, step, out),
            }
        }
        PathStep::NaN => {
            fail_index_nan(v)?;
            walk_base_and_project_borrowed(&Value::Null, steps, at + 1, path, step, out)
        }
        PathStep::Range { start, end, raw } => {
            let mut sliced = Vec::new();
            let end_28__ = 'defer_28: {
                match slice_into_raw(v, *start, *end, raw, false, &mut sliced) {
                    Ok(v) => v,
                    Err(e) => break 'defer_28 Err(e),
                };
                walk_base_and_project_borrowed(&sliced[0], steps, at + 1, path, step, out)
            };
            drain_buf_iter(&mut sliced);
            end_28__
        }
    }
}
