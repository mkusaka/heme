//! `apps/bjq/jq_stdlib/recurse_paths.blood`.
use crate::*;

// ---------------------------------------------------------------- recurse / paths
/// The direct children `recurse` descends into: `.[]?` when no expression is given, otherwise
/// the values `f` makes, keeping only those `cond` accepts. A fault in either filter is held
/// until the children made before it have been descended.
pub(crate) fn recurse_children(
    ast: &mut Ast,
    f: Option<NodeId>,
    cond: Option<NodeId>,
    node: &Value,
    out: &mut Vec<Value>,
) -> Result<Option<HeldFault>, Fault> {
    let mut made: Vec<Value> = Vec::new();
    let mut held: Option<HeldFault> = match f {
        Some(g) => eval_held(ast, g, node, &mut made),
        None => {
            iterate_into(node, true, 0, &mut made)?;
            None
        }
    };
    let Some(c) = cond else {
        move_buf_into(made, out);
        return Ok(held);
    };
    let end_1__ = {
        let end_2__ = 'defer_2: {
            for i in 0..made.len() as u64 {
                let child = &made[i as usize];
                let mut ok: Vec<Value> = Vec::new();
                let end_4__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_4: {
                    rt::Flow::Value({
                        let failed = eval_held(ast, c, child, &mut ok);
                        // jq's `select(cond)` passes its input once per truthy cond output, so a
                        // multi-valued predicate can descend the same child twice.
                        for k in 0..ok.len() as u64 {
                            if truthy(&ok[k as usize]) {
                                out.push_grown(clone_value(child));
                            }
                        }
                        if matches!(failed, Some(_)) {
                            break 'defer_4 rt::Flow::Return(Ok(failed));
                        }
                    })
                };
                drain_buf_iter(&mut ok);
                match end_4__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_2 v,
                }
            }
            Ok(std::mem::replace(&mut held, None))
        };
        drop_held_fault(&mut held);
        end_2__
    };
    drain_buf_iter(&mut made);
    end_1__
}

/// `recurse`, `recurse_down`, `recurse(f)`, and `recurse(f; cond)`: the input and every
/// descendant in jq's preorder `., (f | r)`. The stack is explicit, so a deep document cannot
/// overflow the native one; [[MAX_LOOP_STEPS]] bounds custom `f`/`cond` generators while plain
/// document walks run to completion.
pub(crate) fn recurse_all_into(
    ast: &mut Ast,
    f: Option<NodeId>,
    cond: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let custom = matches!(f, Some(_));
    let bounded = custom || matches!(cond, Some(_));
    let before = out.len() as u64;
    let mut stack: Vec<Value> = vec![clone_value(input)];
    let mut held: Option<HeldFault> = None;
    let end_6__ = 'defer_6: {
        let mut steps: u64 = 0;
        while !stack.is_empty() {
            if bounded && steps >= MAX_LOOP_STEPS {
                drain_buf_iter(&mut stack);
                break 'defer_6 Err(runtime("recurse ran too long"));
            }
            if bounded {
                steps += 1;
            }
            let node: Value = stack.pop().expect("pop of an empty buffer");
            let mut children: Vec<Value> = Vec::new();
            let failed = match recurse_children(ast, f, cond, &node, &mut children) {
                Ok(v) => v,
                Err(e) => break 'defer_6 Err(e),
            };
            if matches!(failed, Some(_)) {
                // The fault comes before every node still waiting, so those are never reached.
                drain_buf_iter(&mut stack);
                drop_held_fault(&mut held);
                held = failed;
            }
            // Push the last child first so the first child pops first (preorder).
            while !children.is_empty() {
                stack.push_grown(children.pop().expect("pop of an empty buffer"));
            }
            out.push_grown(node);
        }
        if custom && out.len() as u64 > before {
            let last = out.pop().expect("pop of an empty buffer");
            out.push_grown(match check_owned_depth(last, MAX_TREE_DEPTH) {
                Ok(v) => v,
                Err(e) => break 'defer_6 Err(e),
            });
        }
        raise_held(ast, &mut held)
    };
    drop_held_fault(&mut held);
    end_6__
}

/// Plain `recurse` / `..` under a limit: each node runs through the rest of the pipe as it is
/// visited. Document trees are finite, so this walk runs without a step cap.
pub(crate) fn recurse_tree_limited(
    ast: &mut Ast,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    eval_pipe_limited(ast, conts, at, input, stop, sink)?;
    if sink_reached(sink, stop) {
        return Ok(());
    }
    let mut frames: Vec<WalkFrame> = Vec::new();
    let first_child = walk_descend(clone_value(input), false, &mut frames);
    let WalkDescend::Child {
        value: start,
        step: _,
    } = first_child
    else {
        return Ok(());
    };
    let mut cur = start;
    let res: Option<Fault> = match 'try_9: {
        loop {
            if sink_reached(sink, stop) {
                drop_value_iter(cur);
                break;
            }
            match eval_pipe_limited(ast, conts, at, &cur, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            if sink_reached(sink, stop) {
                drop_value_iter(cur);
                break;
            }
            let child_opt = walk_descend(cur, false, &mut frames);
            if let WalkDescend::Child {
                value: next,
                step: _,
            } = child_opt
            {
                cur = next;
                continue;
            }
            cur = Value::Null;
            let mut stepped = false;
            while !frames.is_empty() {
                if sink_reached(sink, stop) {
                    break;
                }
                let popped = walk_pop_next(&mut frames, false);
                if let WalkNext::Child {
                    value: next,
                    step: _,
                } = popped
                {
                    cur = next;
                    stepped = true;
                    break;
                }
            }
            if !stepped {
                break;
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    drop_walk_frames(frames);
    if let Some(err) = &res {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn recurse_limited(
    ast: &mut Ast,
    f: Option<NodeId>,
    cond: Option<NodeId>,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if matches!(f, None) && matches!(cond, None) {
        recurse_tree_limited(ast, input, conts, at, stop, sink)?;
        return Ok(());
    }
    let custom = matches!(f, Some(_));
    let mut stack: Vec<Value> = vec![clone_value(input)];
    let mut held: Option<HeldFault> = None;
    let end_12__ = 'defer_12: {
        let mut steps: u64 = 0;
        while !stack.is_empty() {
            if sink_reached(sink, stop) {
                drain_buf_iter(&mut stack);
                break 'defer_12 Ok(());
            }
            if steps >= MAX_LOOP_STEPS {
                drain_buf_iter(&mut stack);
                break 'defer_12 Err(runtime("recurse ran too long"));
            }
            steps = steps + 1;
            let node: Value = stack.pop().expect("pop of an empty buffer");
            if let Err(err) = eval_pipe_limited(ast, conts, at, &node, stop, sink) {
                drop_value_iter(node);
                drain_buf_iter(&mut stack);
                break 'defer_12 Err(err.clone());
            }
            if sink_reached(sink, stop) {
                if custom {
                    let checked = match check_owned_depth(node, MAX_TREE_DEPTH) {
                        Ok(v) => v,
                        Err(err) => {
                            drain_buf_iter(&mut stack);
                            break 'defer_12 Err(err);
                        }
                    };
                    drop_value_iter(checked);
                } else {
                    drop_value_iter(node);
                }
                drain_buf_iter(&mut stack);
                break 'defer_12 Ok(());
            }
            let mut children: Vec<Value> = Vec::new();
            let failed = match recurse_children(ast, f, cond, &node, &mut children) {
                Ok(v) => v,
                Err(e) => break 'defer_12 Err(e),
            };
            if matches!(failed, Some(_)) {
                drain_buf_iter(&mut stack);
                drop_held_fault(&mut held);
                held = failed;
            }
            if custom && children.is_empty() && stack.is_empty() {
                let checked = match check_owned_depth(node, MAX_TREE_DEPTH) {
                    Ok(v) => v,
                    Err(e) => break 'defer_12 Err(e),
                };
                drop_value_iter(checked);
            } else {
                drop_value_iter(node);
            }
            while !children.is_empty() {
                stack.push_grown(children.pop().expect("pop of an empty buffer"));
            }
        }
        raise_held(ast, &mut held)
    };
    drop_held_fault(&mut held);
    end_12__
}

pub(crate) fn paths_emit_node(
    ast: &mut Ast,
    filter: Option<NodeId>,
    leaves_only: bool,
    node: &Value,
    steps: &[PathStep],
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let leaf = !matches!(node, Value::List(_)) && !matches!(node, Value::Object(_));
    if leaves_only && !leaf {
        return Ok(());
    }
    let at_root = steps.is_empty();
    if let Some(f) = filter {
        if let Node::Call { op, arg: None } = ast.nodes[f.raw as usize]
            && let Some(which) = type_pick_of_builtin(op)
        {
            if at_root || !type_pick_holds(which, node) || !truthy(node) {
                return Ok(());
            }
            let path = path_value_of(steps);
            eval_pipe_owned_limited(ast, conts, at, path, stop, sink)?;
            return Ok(());
        }
        if at_root {
            // jq defines `paths(f)` as `path(recurse | select(f)) | select(. != [])`, so `f`
            // runs to completion on the root for errors and side effects without emitting `[]`.
            let mut discard = sink_buf(Vec::new());
            discard.mode = SinkMode::Discard;
            eval_stage_limited(ast, f, &no_conts(), 0, node, None, &mut discard)?;
            return Ok(());
        }
        let path = path_value_of(steps);
        let slot = ast.binds.len() as u64;
        ast.binds.push_grown(path);
        let end_15__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_15: {
            rt::Flow::Value({
                let tail = conts_prefix(
                    Cont {
                        id: f,
                        env: ast.cur,
                        kind: ContKind::KeepBound(slot),
                    },
                    conts,
                    at,
                );
                match eval_stage_limited(ast, f, &tail, 0, node, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_15 rt::Flow::Return(Err(e)),
                };
            })
        };
        truncate_vec_values_iter(&mut ast.binds, slot);
        match end_15__ {
            rt::Flow::Value(()) => {}
            rt::Flow::Return(v) => return v,
        }
    } else if !at_root {
        let path = path_value_of(steps);
        eval_pipe_owned_limited(ast, conts, at, path, stop, sink)?;
    };
    Ok(())
}

pub(crate) fn paths_deep(
    ast: &mut Ast,
    filter: Option<NodeId>,
    leaves_only: bool,
    start: Value,
    prefix: &mut Vec<PathStep>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let base_len = prefix.len() as u64;
    let mut frames: Vec<WalkFrame> = Vec::new();
    let mut cur = start;
    let res: Option<Fault> = match 'try_16: {
        loop {
            if sink_reached(sink, stop) {
                drop_value_iter(cur);
                break;
            }
            match paths_emit_node(
                ast,
                filter,
                leaves_only,
                &cur,
                prefix,
                conts,
                at,
                stop,
                sink,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            if sink_reached(sink, stop) {
                drop_value_iter(cur);
                break;
            }
            if let Some(next) = walk_descend_path(cur, &mut frames, prefix) {
                cur = next;
                continue;
            }
            cur = Value::Null;
            let mut stepped = false;
            while !frames.is_empty() {
                prefix.truncate(prefix.len() - 1);
                if sink_reached(sink, stop) {
                    break;
                }
                if let Some(next) = walk_pop_next_path(&mut frames, prefix) {
                    cur = next;
                    stepped = true;
                    break;
                }
            }
            if !stepped {
                break;
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    prefix.truncate(base_len as usize);
    drop_walk_frames(frames);
    if let Some(err) = &res {
        return Err(err.clone());
    };
    Ok(())
}

/// One node's descendants for `paths`: every array element and object member in written order.
pub(crate) fn paths_walk(
    ast: &mut Ast,
    filter: Option<NodeId>,
    leaves_only: bool,
    node: &Value,
    prefix: &mut Vec<PathStep>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    if prefix.len() as u64 >= FAST_WALK_DEPTH {
        paths_deep(
            ast,
            filter,
            leaves_only,
            clone_value(node),
            prefix,
            conts,
            at,
            stop,
            sink,
        )?;
        return Ok(());
    }
    paths_emit_node(
        ast,
        filter,
        leaves_only,
        node,
        prefix,
        conts,
        at,
        stop,
        sink,
    )?;
    match node {
        Value::List(items) => {
            for i in 0..items.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                prefix.push_grown(array_step(i as i64));
                paths_walk(
                    ast,
                    filter,
                    leaves_only,
                    &items[i as usize],
                    prefix,
                    conts,
                    at,
                    stop,
                    sink,
                )?;
                prefix.truncate(prefix.len() - 1);
            }
            Ok(())
        }
        Value::Object(JsonObj { keys, values, .. }) => {
            for i in 0..keys.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                prefix.push_grown(PathStep::Key(keys[i as usize].clone()));
                paths_walk(
                    ast,
                    filter,
                    leaves_only,
                    &values[i as usize],
                    prefix,
                    conts,
                    at,
                    stop,
                    sink,
                )?;
                prefix.truncate(prefix.len() - 1);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) fn paths_limited(
    ast: &mut Ast,
    filter: Option<NodeId>,
    leaves_only: bool,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut prefix: Vec<PathStep> = Vec::new();
    paths_walk(
        ast,
        filter,
        leaves_only,
        input,
        &mut prefix,
        conts,
        at,
        stop,
        sink,
    )
}

pub(crate) fn paths_into_values(
    ast: &mut Ast,
    filter: Option<NodeId>,
    leaves_only: bool,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut sink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_22 = DiscardStdio::provide();

        match 'try_21: {
            match paths_limited(
                ast,
                filter,
                leaves_only,
                input,
                &no_conts(),
                0,
                None,
                &mut sink,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    };
    *out = sink.items;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

// ---------------------------------------------------------------- getpath / setpath / delpaths
pub(crate) fn get_path_value(input: &Value, path: &Value) -> Result<Value, Fault> {
    let steps = path_steps_of_value(path)?;
    path_value(input, &steps, 0)
}

pub(crate) fn set_path_value(input: &Value, path: &Value, value: &Value) -> Result<Value, Fault> {
    let steps = path_steps_of_value(path)?;
    path_set_owned(input, &steps, clone_value(value))
}

/// `setpath(path; value)`: every (path, value) pair the two filters make writes one result.
/// The value filter runs first and the pairs are written values-outer/paths-inner, exactly jq's
/// argument order: `setpath(123; empty)` makes no value (so the non-array path is never
/// looked at), while `setpath([1]; 1,2)` writes one result per value.
pub(crate) fn setpath_into(
    ast: &mut Ast,
    path: NodeId,
    value: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut values: Vec<Value> = Vec::new();
    eval_into(ast, value, input, &mut values)?;
    if values.is_empty() {
        return Ok(());
    }
    let mut paths: Vec<Value> = Vec::new();
    eval_into(ast, path, input, &mut paths)?;
    for k in 0..values.len() as u64 {
        for i in 0..paths.len() as u64 {
            let res = set_path_value(input, &paths[i as usize], &values[k as usize])?;
            observe_setpath_depth(ast, &paths[i as usize], &values[k as usize]);
            out.push_grown(res);
        }
    }
    Ok(())
}

/// Owned `setpath(path; value)`: when both filters emit a single item (the common fold/reduce
/// case), moves `input` and the value directly into `edit_path_guarded` after guarding `val`.
pub(crate) fn setpath_owned_into(
    ast: &mut Ast,
    path: NodeId,
    value: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut values: Vec<Value> = Vec::new();
    let end_25__ = 'defer_25: {
        if let Err(err) = eval_into(ast, value, &input, &mut values) {
            drop_value_iter(input);
            break 'defer_25 Err(err.clone());
        }
        if values.is_empty() {
            drop_value_iter(input);
            break 'defer_25 Ok(());
        }
        let mut paths: Vec<Value> = Vec::new();
        let end_26__ = 'defer_26: {
            if let Err(err) = eval_into(ast, path, &input, &mut paths) {
                drop_value_iter(input);
                break 'defer_26 Err(err.clone());
            }
            if paths.is_empty() {
                drop_value_iter(input);
                break 'defer_26 Ok(());
            }
            if values.len() == 1 && paths.len() == 1 {
                let steps: Vec<PathStep> = match path_steps_of_value(&paths[0]) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(input);
                        break 'defer_26 Err(err.clone());
                    }
                };
                if steps.len() as u64 > MAX_TREE_DEPTH {
                    drop_value_iter(input);
                    break 'defer_26 Err(runtime("Path too deep"));
                }
                let steps_view = &steps[..];
                let val: Value = match graft_depth_guard(
                    ast,
                    values.pop().expect("pop of an empty buffer"),
                    effective_path_depth(steps_view),
                ) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(input);
                        break 'defer_26 Err(err);
                    }
                };
                let res: Value = match edit_path_guarded(input, steps_view, Some(val)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_26 Err(e),
                };
                out.push_grown(res);
                break 'defer_26 Ok(());
            }
            if let Err(err) = 'try_27: {
                for k in 0..values.len() as u64 {
                    for i in 0..paths.len() as u64 {
                        let res: Value =
                            match set_path_value(&input, &paths[i as usize], &values[k as usize]) {
                                Ok(v) => v,
                                Err(e) => break 'try_27 Err(e),
                            };
                        observe_setpath_depth(ast, &paths[i as usize], &values[k as usize]);
                        out.push_grown(res);
                    }
                }
                Ok(())
            } {
                drop_value_iter(input);
                break 'defer_26 Err(err);
            }
            drop_value_iter(input);
            Ok(())
        };
        drain_buf_iter(&mut paths);
        end_26__
    };
    drain_buf_iter(&mut values);
    end_25__
}

/// One `setpath` result: the document is cloned once for this pair because `path_set` consumes
/// the tree it rewrites, and every pair starts from the original.
pub(crate) fn path_set_owned(
    input: &Value,
    steps: &[PathStep],
    value: Value,
) -> Result<Value, Fault> {
    path_set(clone_value(input), steps, 0, value)
}

/// `delpaths([[p], [q], ...])`: each argument value is an array of paths; all of its paths are
/// removed by [[delete_paths]].
pub(crate) fn remove_paths(input: &Value, group: &Value) -> Result<Value, Fault> {
    let Value::List(items) = group else {
        return Err(runtime("Paths must be specified as an array"));
    };
    let mut paths = Vec::with_capacity(items.len());
    for i in 0..items.len() as u64 {
        if !matches!(items[i as usize], Value::List(_)) {
            return Err(runtime(&rt::text(&[
                &"Path must be specified as array, not ",
                &type_name(&items[i as usize]),
            ])));
        }
        let steps = path_steps_of_value(&items[i as usize])?;
        paths.push_grown(Path { steps });
    }
    delete_paths(clone_value(input), paths)
}
