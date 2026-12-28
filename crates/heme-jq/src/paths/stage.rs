//! `apps/bjq/paths/stage.blood`.
use crate::*;

pub(crate) fn path_getpath_one(
    ast: &mut Ast,
    path_val: &Value,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let base = prefix.len() as u64;
    let end_1__ = 'defer_1: {
        let steps = match path_steps_of_value(path_val) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        let next_val = if !detached.is_empty() {
            match path_value(&detached[0], &steps, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e),
            }
        } else {
            match path_value(at_path, &steps, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e),
            }
        };
        if detached.is_empty() {
            let mut holder = vec![next_val];
            let end_2__ = {
                for step in steps.iter() {
                    prefix.push_grown(step.clone());
                }
                let empty_det: [Value; 0] = [];
                path_continue(ast, pconts, at, prefix, &holder[0], &empty_det[..0], t_idx)
            };
            drain_buf_iter(&mut holder);
            end_2__
        } else {
            let mut det_box = Vec::new();
            let end_4__ = {
                set_detached_box(at_path, next_val, &mut det_box);
                path_continue(ast, pconts, at, prefix, at_path, &det_box, t_idx)
            };
            drain_buf_iter(&mut det_box);
            end_4__
        }
    };
    prefix.truncate(base as usize);
    end_1__
}

pub(crate) fn path_stage_at(
    ast: &mut Ast,
    id: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    // A lexical alias of the current value preserves any detachment.
    // An alias of the selected node can also rejoin that exact path.
    if matches!(ast.nodes[id.raw as usize], Node::EnvVar { .. }) {
        let origin = read_origin(ast, id);
        if matches!(origin, ReadOrigin::Selected) {
            let empty: [Value; 0] = [];
            path_continue(ast, pconts, at, prefix, at_path, &empty[..0], t_idx)?;
            return Ok(());
        }
        if matches!(origin, ReadOrigin::Input) {
            path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)?;
            return Ok(());
        }
    }
    if ast.path_borrows < MAX_BORROW_PIPE_DEPTH
        && detached.is_empty()
        && at < pconts.len() as u64
        && matches!(pconts[at as usize].kind, PathContKind::Step)
        && matches!(
            ast.nodes[pconts[at as usize].id.raw as usize],
            Node::Identity | Node::Field { .. } | Node::Index { .. }
        )
    {
        match ast.nodes[id.raw as usize] {
            Node::Identity => {
                path_stage_borrow_next(ast, pconts, at, prefix, at_path, t_idx)?;
                return Ok(());
            }
            Node::Field { ref name, optional } => {
                let saved = prefix.len() as u64;
                let end_5__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_5: {
                    match at_path {
                        Value::Object(obj) => {
                            prefix.push_grown(PathStep::Key(rt::owned(&name)));
                            match json_obj_find_idx(obj, name) {
                                Some(pos) => match path_stage_borrow_next(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &obj.values[pos as usize],
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e)),
                                },
                                None => match path_stage_borrow_next(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &Value::Null,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e)),
                                },
                            }
                        }
                        Value::Null => {
                            prefix.push_grown(PathStep::Key(rt::owned(&name)));
                            match path_stage_borrow_next(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &Value::Null,
                                t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e)),
                            };
                        }
                        _ => {
                            if !optional {
                                match fail_field(at_path, name) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e)),
                                };
                            }
                        }
                    }
                    break 'defer_5 rt::Flow::Return(Ok(()));
                };
                prefix.truncate(saved as usize);
                match end_5__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            Node::Index { index, optional } => {
                let saved = prefix.len() as u64;
                let end_6__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_6: {
                    match at_path {
                        Value::List(items) => {
                            prefix.push_grown(array_step(index));
                            match resolve_index(items.len() as u64, index) {
                                Some(pos) => match path_stage_borrow_next(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &items[pos as usize],
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                                },
                                None => match path_stage_borrow_next(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &Value::Null,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                                },
                            }
                        }
                        Value::Null => {
                            prefix.push_grown(array_step(index));
                            match path_stage_borrow_next(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &Value::Null,
                                t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                            };
                        }
                        _ => {
                            if !optional {
                                match fail_index_i64(at_path, index) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                                };
                            }
                        }
                    }
                    break 'defer_6 rt::Flow::Return(Ok(()));
                };
                prefix.truncate(saved as usize);
                match end_6__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            _ => {}
        }
    }
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[id.raw as usize]) } {
        Node::Identity => path_continue(ast, pconts, at, prefix, at_path, detached, t_idx),
        Node::Literal(value) => {
            let mut det_box = Vec::new();
            let end_7__ = {
                set_detached_box(at_path, clone_value(value), &mut det_box);
                path_continue(ast, pconts, at, prefix, at_path, &det_box, t_idx)
            };
            drain_buf_iter(&mut det_box);
            end_7__
        }
        Node::Field { name, optional } => path_step_single(
            ast,
            &PathStep::Key(rt::owned(&name)),
            *optional,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        ),
        Node::Index { index, optional } => path_step_single(
            ast,
            &array_step(*index),
            *optional,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        ),
        Node::Slice { from, to, optional } => path_step_single(
            ast,
            &range_step(*from, *to),
            *optional,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        ),
        Node::Iterate(optional) => {
            path_iterate_step(ast, *optional, pconts, at, prefix, at_path, detached, t_idx)
        }
        Node::DynIndex { .. } | Node::DynSlice { .. } => {
            path_dynamic(ast, id, pconts, at, prefix, at_path, detached, t_idx)
        }
        Node::Recurse
        | Node::Call {
            op: Builtin::Recurse | Builtin::RecurseDown,
            arg: None,
        } => path_recurse_all(ast, pconts, at, prefix, at_path, detached, t_idx),
        Node::Call {
            op: Builtin::Recurse,
            arg: Some(step),
        } => path_recurse_custom(
            ast, id, *step, None, pconts, at, prefix, at_path, detached, t_idx,
        ),
        Node::Call2 {
            op: Builtin::Recurse,
            a,
            b,
        } => path_recurse_custom(
            ast,
            id,
            *a,
            Some(*b),
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        ),
        Node::Call2 {
            op: Builtin::While,
            a,
            b,
        } => path_while(
            ast, id, *a, *b, pconts, at, prefix, at_path, detached, t_idx,
        ),
        Node::Call2 {
            op: Builtin::Until,
            a,
            b,
        } => path_until(
            ast, id, *a, *b, pconts, at, prefix, at_path, detached, t_idx,
        ),
        Node::Call {
            op: Builtin::Repeat,
            arg: Some(body),
        } => {
            // Bound collected path allocations under strict address-space caps
            // while still bounding silent `repeat(empty)` at MAX_LOOP_STEPS.
            let mut steps: u64 = 0;
            let start_emitted: u64 = path_target_len(&ast.path_targets[t_idx as usize]);
            while !path_target_done(ast, t_idx) {
                if steps >= MAX_LOOP_STEPS
                    || path_target_len(&ast.path_targets[t_idx as usize]) - start_emitted >= 65_536
                {
                    return Err(runtime("repeat ran too long"));
                }
                steps += 1;
                path_stage_at(ast, *body, pconts, at, prefix, at_path, detached, t_idx)?;
            }
            Ok(())
        }
        Node::Pipe { .. } => {
            let steps = flatten_forward(ast, id);
            let inner = pconts_of(ast, &steps);
            if inner.is_empty() {
                path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)?;
                return Ok(());
            }
            if at >= pconts.len() as u64 {
                path_stage_at(ast, steps[0], &inner, 1, prefix, at_path, detached, t_idx)?;
                return Ok(());
            }
            let mut joined =
                Vec::with_capacity((inner.len() as u64 + pconts.len() as u64 - at) as usize);
            for i in 0..inner.len() as u64 {
                joined.push_grown(inner[i as usize]);
            }
            for i in at..pconts.len() as u64 {
                joined.push_grown(pconts[i as usize]);
            }
            path_stage_at(ast, steps[0], &joined, 1, prefix, at_path, detached, t_idx)
        }
        Node::Comma { .. } => {
            let parts = comma_parts(ast, id);
            let mut i = parts.len() as u64;
            while i > 0 && !path_target_done(ast, t_idx) {
                i -= 1;
                path_stage_at(
                    ast,
                    parts[i as usize],
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
            }
            Ok(())
        }
        Node::If { cond, then, els } => {
            if multiple(&ast.flow, *cond) {
                path_stream_subexpr(
                    ast,
                    id,
                    *cond,
                    PathOpKind::IfCond {
                        then: *then,
                        els: *els,
                    },
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
                return Ok(());
            }
            let mut choices = Vec::new();
            let end_12__ = 'defer_12: {
                match path_subexpr_into(ast, *cond, at_path, detached, &mut choices) {
                    Ok(v) => v,
                    Err(e) => break 'defer_12 Err(e),
                };
                for i in 0..choices.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_12 Ok(());
                    }
                    let chosen = if truthy(&choices[i as usize]) {
                        *then
                    } else {
                        *els
                    };
                    match path_stage_at(ast, chosen, pconts, at, prefix, at_path, detached, t_idx) {
                        Ok(v) => v,
                        Err(e) => break 'defer_12 Err(e),
                    };
                }
                Ok(())
            };
            drain_buf_iter(&mut choices);
            end_12__
        }
        Node::Call {
            op: Builtin::First | Builtin::Last,
            arg: None,
        } => {
            let index = if matches!(
                ast.nodes[id.raw as usize],
                Node::Call {
                    op: Builtin::First,
                    ..
                }
            ) {
                0i64
            } else {
                -1
            };
            path_step_single(
                ast,
                &array_step(index),
                false,
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            )
        }
        Node::Call {
            op: Builtin::Nth,
            arg: Some(arg),
        } => {
            if multiple(&ast.flow, *arg) {
                path_stream_subexpr(
                    ast,
                    id,
                    *arg,
                    PathOpKind::NthKey,
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
                return Ok(());
            }
            let mut keys = Vec::new();
            let end_14__ = 'defer_14: {
                match path_subexpr_into(ast, *arg, at_path, detached, &mut keys) {
                    Ok(v) => v,
                    Err(e) => break 'defer_14 Err(e),
                };
                for i in 0..keys.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_14 Ok(());
                    }
                    let step = dynamic_step(&keys[i as usize]);
                    match path_step_single(
                        ast, &step, false, pconts, at, prefix, at_path, detached, t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_14 Err(e),
                    };
                }
                Ok(())
            };
            drain_buf_iter(&mut keys);
            end_14__
        }
        Node::Call {
            op: Builtin::First,
            arg: Some(arg),
        } => path_take_limited(
            ast,
            id,
            Some(1),
            *arg,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        ),
        Node::Call2 {
            op: Builtin::Limit | Builtin::Skip | Builtin::Nth,
            a,
            b,
        } => {
            let op = match &ast.nodes[id.raw as usize] {
                Node::Call2 { op: k, .. } => *k,
                _ => Builtin::Limit,
            };
            path_counted_gen(
                ast, id, op, *a, *b, pconts, at, prefix, at_path, detached, t_idx,
            )
        }
        Node::Try { body, handler } => {
            let base = prefix.len() as u64;
            ast.try_seq += 1;
            let tok = ast.try_seq;
            let body_conts = pconts_prefix(
                PathCont {
                    id: *body,
                    env: ast.cur,
                    kind: PathContKind::TryExit(tok),
                },
                pconts,
                at,
            );
            let caught: Option<Str> = match 'try_16: {
                match path_stage_at(ast, *body, &body_conts, 0, prefix, at_path, detached, t_idx) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(Fault {
                    kind: FaultKind::Runtime,
                    msg,
                    path,
                }) => {
                    if ast.path_targets[t_idx as usize].escaped {
                        return Err(Fault {
                            kind: FaultKind::Runtime,
                            msg: msg.clone(),
                            path,
                        });
                    }
                    if let Some(esc) = ast.try_escape
                        && esc <= tok
                    {
                        if esc == tok {
                            ast.try_escape = None;
                        }
                        return Err(Fault {
                            kind: FaultKind::Runtime,
                            msg: msg.clone(),
                            path,
                        });
                    }
                    Some(msg)
                }
                Err(other) => {
                    if let Some(esc) = ast.try_escape
                        && esc == tok
                    {
                        ast.try_escape = None;
                    }
                    prefix.truncate(base as usize);
                    return Err(other);
                }
            };
            if let Some(message) = &caught {
                prefix.truncate(base as usize);
                let raised = take_error_value(ast);
                if let Some(h) = *handler {
                    let arg = raised.unwrap_or_else(|| Value::Str(rt::owned(&message)));
                    let mut det_box = Vec::new();
                    let end_17__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_17: {
                        rt::Flow::Value({
                            set_detached_box(at_path, arg, &mut det_box);
                            match path_stage_at(
                                ast, h, pconts, at, prefix, at_path, &det_box, t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_17 rt::Flow::Return(Err(e)),
                            };
                        })
                    };
                    drain_buf_iter(&mut det_box);
                    match end_17__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => return v,
                    }
                }
            };
            Ok(())
        }
        Node::Binary {
            op: BinOp::Alt,
            left,
            right,
        } => {
            let slot = ast.alt_seen.len() as u64;
            ast.alt_seen.push_grown(false);
            let end_18__ = 'defer_18: {
                let alt_conts = pconts_prefix(
                    PathCont {
                        id: *left,
                        env: ast.cur,
                        kind: PathContKind::Alt(slot),
                    },
                    pconts,
                    at,
                );
                match path_stage_at(ast, *left, &alt_conts, 0, prefix, at_path, detached, t_idx) {
                    Ok(v) => v,
                    Err(e) => break 'defer_18 Err(e),
                };
                if !ast.alt_seen[slot as usize] && !path_target_done(ast, t_idx) {
                    match path_stage_at(ast, *right, pconts, at, prefix, at_path, detached, t_idx) {
                        Ok(v) => v,
                        Err(e) => break 'defer_18 Err(e),
                    };
                };
                Ok(())
            };
            ast.alt_seen.truncate(slot as usize);
            end_18__
        }
        Node::Call {
            op: Builtin::Getpath,
            arg: Some(arg),
        } => {
            if multiple(&ast.flow, *arg) {
                path_stream_subexpr(
                    ast,
                    id,
                    *arg,
                    PathOpKind::GetpathArg,
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
                return Ok(());
            }
            let mut paths = Vec::new();
            let end_19__ = 'defer_19: {
                match path_subexpr_into(ast, *arg, at_path, detached, &mut paths) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e),
                };
                for i in 0..paths.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_19 Ok(());
                    }
                    match path_getpath_one(
                        ast,
                        &paths[i as usize],
                        pconts,
                        at,
                        prefix,
                        at_path,
                        detached,
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_19 Err(e),
                    };
                }
                Ok(())
            };
            drain_buf_iter(&mut paths);
            end_19__
        }
        Node::Call {
            op:
                Builtin::Arrays
                | Builtin::Objects
                | Builtin::Iterables
                | Builtin::Booleans
                | Builtin::Values
                | Builtin::Numbers
                | Builtin::Strings
                | Builtin::Scalars
                | Builtin::Finites
                | Builtin::Normals
                | Builtin::Nulls,
            ..
        } => {
            let mut kept = Vec::new();
            let end_21__ = 'defer_21: {
                match path_subexpr_into(ast, id, at_path, detached, &mut kept) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e),
                };
                if !kept.is_empty() {
                    match path_continue(ast, pconts, at, prefix, at_path, detached, t_idx) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e),
                    };
                };
                Ok(())
            };
            drain_buf_iter(&mut kept);
            end_21__
        }
        Node::Call {
            op: Builtin::Empty, ..
        } => Ok(()),
        Node::Call {
            op: Builtin::Select,
            arg: Some(cond),
        } => {
            if multiple(&ast.flow, *cond) {
                path_stream_subexpr(
                    ast,
                    id,
                    *cond,
                    PathOpKind::SelectCond,
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
                return Ok(());
            }
            let mut hits = Vec::new();
            let end_22__ = 'defer_22: {
                match path_subexpr_into(ast, *cond, at_path, detached, &mut hits) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e),
                };
                for i in 0..hits.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_22 Ok(());
                    }
                    if truthy(&hits[i as usize]) {
                        match path_continue(ast, pconts, at, prefix, at_path, detached, t_idx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_22 Err(e),
                        };
                    }
                }
                Ok(())
            };
            drain_buf_iter(&mut hits);
            end_22__
        }
        Node::Call { op, arg } if matches!(*op, Builtin::Stderr | Builtin::Debug) => {
            if !detached.is_empty() {
                path_diagnostic(ast, *op, *arg, &detached[0])?;
            } else {
                path_diagnostic(ast, *op, *arg, at_path)?;
            }
            path_continue(ast, pconts, at, prefix, at_path, detached, t_idx)
        }
        Node::CallUser { func, holder, args } => {
            let caller = ast.cur;
            let frame = open_call(ast, *holder, args)?;
            let end_24__ = {
                paths_call_arguments(
                    ast, *func, frame, 0, pconts, at, prefix, at_path, detached, t_idx,
                )
            };
            close_call(ast, frame, caller);
            end_24__
        }
        Node::CallParam { holder, slot, .. } => paths_call_param_into(
            ast, *holder, *slot, pconts, at, prefix, at_path, detached, t_idx,
        ),
        Node::Bind { expr, .. } => {
            paths_bind_into(ast, id, *expr, pconts, at, prefix, at_path, detached, t_idx)
        }
        _ => {
            if multiple(&ast.flow, id) {
                path_stream_subexpr(
                    ast,
                    id,
                    id,
                    PathOpKind::DetachedVal,
                    pconts,
                    at,
                    prefix,
                    at_path,
                    detached,
                    t_idx,
                )?;
                return Ok(());
            }
            let mut made = Vec::new();
            let end_25__ = 'defer_25: {
                match path_subexpr_into(ast, id, at_path, detached, &mut made) {
                    Ok(v) => v,
                    Err(e) => break 'defer_25 Err(e),
                };
                let mut det_box = Vec::new();
                let end_26__ = 'defer_26: {
                    for i in 0..made.len() as u64 {
                        if path_target_done(ast, t_idx) {
                            break 'defer_26 Ok(());
                        }
                        set_detached_box(at_path, clone_value(&made[i as usize]), &mut det_box);
                        match path_continue(ast, pconts, at, prefix, at_path, &det_box, t_idx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_26 Err(e),
                        };
                    }
                    Ok(())
                };
                drain_buf_iter(&mut det_box);
                end_26__
            };
            drain_buf_iter(&mut made);
            end_25__
        }
    }
}

/// A function used as a path has the same argument order and lexical
/// environment as an ordinary call. Only the final body is walked as a path.
pub(crate) fn paths_call_arguments(
    ast: &mut Ast,
    func: u64,
    frame: u64,
    start: u64,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if path_target_done(ast, t_idx) {
        return Ok(());
    }
    let caller = ast.cur;
    let saved = ast.frames[frame as usize].vars.len() as u64;
    let end_28__ = 'defer_28: {
        let step = if !detached.is_empty() {
            match call_step(ast, func, frame, start, &detached[0]) {
                Ok(v) => v,
                Err(e) => break 'defer_28 Err(e),
            }
        } else {
            match call_step(ast, func, frame, start, at_path) {
                Ok(v) => v,
                Err(e) => break 'defer_28 Err(e),
            }
        };
        match step {
            CallStep::Empty => Ok(()),
            CallStep::Ready(body) => {
                ast.cur = frame;
                path_stage_at(ast, body, pconts, at, prefix, at_path, detached, t_idx)
            }
            CallStep::Branch { expr, next } => path_stream_subexpr(
                ast,
                expr,
                expr,
                PathOpKind::CallArg {
                    func,
                    call_frame: frame,
                    next,
                },
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            ),
        }
    };
    {
        ast.cur = caller;
        truncate_vec_values_iter(&mut ast.frames[frame as usize].vars, saved);
    }
    end_28__
}

/// A bare filter parameter used as a path: the argument it closed over, walked in the frame it
/// was written in. `def inc(x): x |= .+1; inc(.[].a)` is the case this exists for.
pub(crate) fn paths_call_param_into(
    ast: &mut Ast,
    holder: u64,
    slot: u64,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let hf = frame_at(ast, holder);
    if slot >= ast.frames[hf as usize].funcs.len() as u64 {
        return Err(runtime("internal: unknown filter parameter"));
    }
    let closure: FuncVal = ast.frames[hf as usize].funcs[slot as usize];
    // A filter parameter is recursion too: a self-passing `def f(g): g; f(f)` counts here.
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    let prev_depth: u64 = ast.depth;
    let prev: u64 = ast.cur;
    ast.depth = prev_depth + 1;
    ast.cur = closure.env;
    let end_29__ = {
        path_stage_at(
            ast,
            closure.body,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )
    };
    {
        ast.cur = prev;
        ast.depth = prev_depth;
    }
    end_29__
}

pub(crate) fn paths_bind_one(
    ast: &mut Ast,
    bind_id: NodeId,
    item: Value,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    let Node::Bind { pattern, body, .. } = (unsafe { rt::held(&ast.nodes[bind_id.raw as usize]) })
    else {
        drop_value_iter(item);
        return Err(runtime("internal: a bind continuation is not a binding"));
    };
    if let Pattern::Var(slot) = pattern {
        let prev = ast.cur;
        let frame = push_frame(ast, prev, single_var_frame_owned(*slot, item), Vec::new());
        let end_30__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_30: {
            match path_stage_at(ast, *body, pconts, at, prefix, at_path, detached, t_idx) {
                Ok(v) => v,
                Err(e) => break 'defer_30 rt::Flow::Return(Err(e)),
            };
            break 'defer_30 rt::Flow::Return(Ok(()));
        };
        pop_frame(ast, frame, prev);
        match end_30__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut holder = vec![item];
    let end_31__ = 'defer_31: {
        let op_slot = push_path_op_frame(
            ast,
            bind_id,
            None,
            t_idx,
            pconts,
            at,
            prefix,
            None,
            clone_value(at_path),
            detached,
        );
        let mut sub_sink = sink_one_stop();
        let err_opt: Option<Fault> = match 'try_32: {
            match {
                let env = ast.cur;
                run_pattern_arms(
                    ast,
                    bind_id,
                    env,
                    PatBody::PathBind {
                        op_slot,
                        body: *body,
                    },
                    &no_conts(),
                    0,
                    &Value::Null,
                    &holder[0],
                    Some(1),
                    &mut sub_sink,
                )
            } {
                Ok(v) => v,
                Err(e) => break 'try_32 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        let (_, escaped_try) = pop_path_op_frame(ast, prefix);
        if let Some(err) = &err_opt {
            merge_try_escape(&mut ast.try_escape, escaped_try);
            break 'defer_31 Err(err.clone());
        };
        Ok(())
    };
    drain_buf_iter(&mut holder);
    end_31__
}

/// `EXPR as PATTERN | BODY` as a path: the body is the path (the binding passes its input
/// through), and every value EXPR makes opens the frame the body is walked in, so a dynamic key
/// in the body sees the variable. `(.a as $x | .b) = "b"` is jq's own example.
pub(crate) fn paths_bind_into(
    ast: &mut Ast,
    bind_id: NodeId,
    expr: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if multiple(&ast.flow, expr) {
        path_stream_subexpr(
            ast,
            bind_id,
            expr,
            PathOpKind::BindVal,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )?;
        return Ok(());
    }
    let mut values: Vec<Value> = Vec::new();
    let end_33__ = 'defer_33: {
        match path_subexpr_into(ast, expr, at_path, detached, &mut values) {
            Ok(v) => v,
            Err(e) => break 'defer_33 Err(e),
        };
        reverse_buf(&mut values);
        while !values.is_empty() && !path_target_done(ast, t_idx) {
            match paths_bind_one(
                ast,
                bind_id,
                values.pop().expect("pop of an empty buffer"),
                pconts,
                at,
                prefix,
                at_path,
                detached,
                t_idx,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_33 Err(e),
            };
        }
        Ok(())
    };
    drain_buf_iter(&mut values);
    end_33__
}
