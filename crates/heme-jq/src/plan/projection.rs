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

pub(crate) fn projected(
    value: Value,
    prefix: Vec<PathStep>,
    rev: &Vec<Projection>,
    out: &mut Vec<PathBranch>,
) -> Result<(), Fault> {
    let mut pending = vec![PathBranch {
        at: rev.len() as u64,
        prefix,
        value,
    }];
    while !pending.is_empty() {
        let branch = pending.pop().expect("pop of an empty buffer");
        let mut path = branch.prefix;
        let mut node = branch.value;
        let mut i = branch.at;
        loop {
            if i == 0 {
                out.push_grown(PathBranch {
                    at: 0,
                    prefix: path,
                    value: node,
                });
                break;
            }
            match &rev[(i - 1) as usize] {
                Projection::At { step, optional } => {
                    let child = match read_child(node, step) {
                        Ok(v) => v,
                        Err(err) => {
                            if !*optional {
                                return Err(err);
                            }
                            break;
                        }
                    };
                    node = child;
                    path.push_grown(step.clone());
                }
                Projection::Each(optional) => {
                    if !*optional {
                        fail_iterate(&node)?;
                    }
                    match &mut node {
                        Value::List(items) => {
                            let mut items = rt::deep::take(items);
                            while !items.is_empty() {
                                let j = items.len() as u64 - 1;
                                let mut p = rt::clone_vec(&path);
                                p.push_grown(array_step(j as i64));
                                pending.push_grown(PathBranch {
                                    at: i - 1,
                                    prefix: p,
                                    value: items.pop().expect("pop of an empty buffer"),
                                });
                            }
                        }
                        Value::Object(obj) => {
                            let obj = rt::deep::take(obj);
                            let mut ks = obj.keys;
                            let mut vs = obj.values;
                            while !vs.is_empty() {
                                let mut p = rt::clone_vec(&path);
                                p.push_grown(PathStep::Key(
                                    ks.pop().expect("pop of an empty buffer"),
                                ));
                                pending.push_grown(PathBranch {
                                    at: i - 1,
                                    prefix: p,
                                    value: vs.pop().expect("pop of an empty buffer"),
                                });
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
}

pub(crate) fn dynamic_into(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut held: Option<HeldFault> = None;
    let end_14__ = 'defer_14: {
        let chains = selections(ast, id, input, &mut held);
        for chain in chains.iter() {
            let mut bases = Vec::new();
            let mut failed = eval_held(ast, chain.target, input, &mut bases);
            let end_16__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_16: {
                rt::Flow::Value({
                    let mut hits: Vec<PathBranch> = Vec::new();
                    let n = bases.len() as u64;
                    for i in 0..n / 2 {
                        bases.swap(i as usize, (n - 1 - i) as usize);
                    }
                    while !bases.is_empty() {
                        if let Err(err) = projected(
                            bases.pop().expect("pop of an empty buffer"),
                            Vec::new(),
                            &chain.rev,
                            &mut hits,
                        ) {
                            drain_buf_iter(&mut bases);
                            drop_held_fault(&mut failed);
                            failed = Some(hold_fault(ast, err));
                        }
                    }
                    for i in 0..hits.len() as u64 / 2 {
                        {
                            let (i__, j__) = (i as usize, (hits.len() as u64 - 1 - i) as usize);
                            hits.swap(i__, j__)
                        };
                    }
                    while !hits.is_empty() {
                        let hit = hits.pop().expect("pop of an empty buffer");
                        out.push_grown(hit.value);
                    }
                    match raise_held(ast, &mut failed) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 rt::Flow::Return(Err(e)),
                    };
                })
            };
            drop_held_fault(&mut failed);
            match end_16__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => break 'defer_14 v,
            }
        }
        raise_held(ast, &mut held)
    };
    drop_held_fault(&mut held);
    end_14__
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
            let end_22__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_22: {
                rt::Flow::Value({
                    match walk_base_and_project_borrowed(&holder[0], steps, k + 1, path, step, out)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
                    };
                })
            };
            drain_buf_iter(&mut holder);
            match end_22__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        return Ok(());
    }
    match &steps[at as usize] {
        PathStep::Raw(key) => {
            let mut holder = vec![raw_subscript(v, key)?];
            let end_23__ =
                { walk_base_and_project_borrowed(&holder[0], steps, at + 1, path, step, out) };
            drain_buf_iter(&mut holder);
            end_23__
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
            let end_24__ = 'defer_24: {
                match slice_into_raw(v, *start, *end, raw, false, &mut sliced) {
                    Ok(v) => v,
                    Err(e) => break 'defer_24 Err(e),
                };
                walk_base_and_project_borrowed(&sliced[0], steps, at + 1, path, step, out)
            };
            drain_buf_iter(&mut sliced);
            end_24__
        }
    }
}
