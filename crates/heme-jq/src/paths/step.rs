//! `apps/bjq/paths/step.blood`.
use crate::*;

pub(crate) fn path_step_single(
    ast: &mut Ast,
    step: &PathStep,
    optional: bool,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if !detached.is_empty() {
        fail_invalid_path_access(step, &detached[0])?;
    }
    let saved = prefix.len() as u64;
    let end_1__ = 'defer_1: {
        if at >= pconts.len() as u64 {
            match step {
                PathStep::Key(name) => {
                    if matches!(at_path, Value::Object(_) | Value::Null) {
                        prefix.push_grown(PathStep::Key(rt::owned(&name)));
                        match path_target_emit(ast, prefix, t_idx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    } else if !optional {
                        match fail_field(at_path, name) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    }
                }
                PathStep::Idx { .. } | PathStep::NaN => {
                    if matches!(at_path, Value::List(_) | Value::Null) {
                        prefix.push_grown(step.clone());
                        match path_target_emit(ast, prefix, t_idx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    } else if !optional {
                        match fail_index_step(at_path, step) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    }
                }
                PathStep::Range { start, end, raw } => {
                    let mut sliced = Vec::new();
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            match slice_into_raw(at_path, *start, *end, raw, optional, &mut sliced)
                            {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e)),
                            };
                            if !sliced.is_empty() {
                                prefix.push_grown(step.clone());
                                match path_target_emit(ast, prefix, t_idx) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e)),
                                };
                            }
                        })
                    };
                    drain_buf_iter(&mut sliced);
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                }
                PathStep::Raw(key) => {
                    let ok: bool = match 'try_3: {
                        let v = match raw_subscript(at_path, key) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        drop_value_iter(v);
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(err) => {
                            if optional {
                                false
                            } else {
                                break 'defer_1 Err(err);
                            }
                        }
                    };
                    if ok {
                        prefix.push_grown(step.clone());
                        match path_target_emit(ast, prefix, t_idx) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e),
                        };
                    }
                }
            }
            break 'defer_1 Ok(());
        }
        match step {
            PathStep::Key(name) => {
                ast.path_borrows += 1;
                let end_4__ = 'defer_4: {
                    match at_path {
                        Value::Object(obj) => {
                            prefix.push_grown(PathStep::Key(rt::owned(&name)));
                            let empty_det: [Value; 0] = [];
                            match json_obj_find_idx(obj, name) {
                                Some(pos) => path_continue_at(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &obj.values[pos as usize],
                                    &empty_det[..0],
                                    t_idx,
                                ),
                                None => path_continue_at(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &Value::Null,
                                    &empty_det[..0],
                                    t_idx,
                                ),
                            }
                        }
                        Value::Null => {
                            prefix.push_grown(PathStep::Key(rt::owned(&name)));
                            let empty_det: [Value; 0] = [];
                            path_continue_at(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &Value::Null,
                                &empty_det[..0],
                                t_idx,
                            )
                        }
                        _ => {
                            if !optional {
                                match fail_field(at_path, name) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e),
                                };
                            };
                            Ok(())
                        }
                    }
                };
                ast.path_borrows -= 1;
                end_4__
            }
            PathStep::Idx { at: idx, .. } => {
                ast.path_borrows += 1;
                let end_5__ = 'defer_5: {
                    match at_path {
                        Value::List(items) => {
                            prefix.push_grown(step.clone());
                            let empty_det: [Value; 0] = [];
                            match resolve_index(items.len() as u64, *idx) {
                                Some(pos) => path_continue_at(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &items[pos as usize],
                                    &empty_det[..0],
                                    t_idx,
                                ),
                                None => path_continue_at(
                                    ast,
                                    pconts,
                                    at,
                                    prefix,
                                    &Value::Null,
                                    &empty_det[..0],
                                    t_idx,
                                ),
                            }
                        }
                        Value::Null => {
                            prefix.push_grown(step.clone());
                            let empty_det: [Value; 0] = [];
                            path_continue_at(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &Value::Null,
                                &empty_det[..0],
                                t_idx,
                            )
                        }
                        _ => {
                            if !optional {
                                match fail_index_step(at_path, step) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e),
                                };
                            };
                            Ok(())
                        }
                    }
                };
                ast.path_borrows -= 1;
                end_5__
            }
            PathStep::NaN => {
                if matches!(at_path, Value::List(_) | Value::Null) {
                    ast.path_borrows += 1;
                    let end_6__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_6: {
                        rt::Flow::Value({
                            prefix.push_grown(PathStep::NaN);
                            let empty_det: [Value; 0] = [];
                            match path_continue_at(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &Value::Null,
                                &empty_det[..0],
                                t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                            };
                        })
                    };
                    ast.path_borrows -= 1;
                    match end_6__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                } else if !optional {
                    match fail_index_nan(at_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e),
                    };
                };
                Ok(())
            }
            PathStep::Range { start, end, raw } => {
                let mut sliced = Vec::new();
                let end_7__ = 'defer_7: {
                    match slice_into_raw(at_path, *start, *end, raw, optional, &mut sliced) {
                        Ok(v) => v,
                        Err(e) => break 'defer_7 Err(e),
                    };
                    if !sliced.is_empty() {
                        prefix.push_grown(step.clone());
                        let empty_det: [Value; 0] = [];
                        match path_continue_at(
                            ast,
                            pconts,
                            at,
                            prefix,
                            &sliced[0],
                            &empty_det[..0],
                            t_idx,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_7 Err(e),
                        };
                    };
                    Ok(())
                };
                drain_buf_iter(&mut sliced);
                end_7__
            }
            PathStep::Raw(key) => {
                let child_opt: Option<Value> = match 'try_8: {
                    Ok(Some(match raw_subscript(at_path, key) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    }))
                } {
                    Ok(v) => v,
                    Err(err) => {
                        if optional {
                            None
                        } else {
                            break 'defer_1 Err(err);
                        }
                    }
                };
                if let Some(child) = child_opt {
                    let mut holder = vec![child];
                    let end_9__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_9: {
                        rt::Flow::Value({
                            prefix.push_grown(step.clone());
                            let empty_det: [Value; 0] = [];
                            match path_continue_at(
                                ast,
                                pconts,
                                at,
                                prefix,
                                &holder[0],
                                &empty_det[..0],
                                t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_9 rt::Flow::Return(Err(e)),
                            };
                        })
                    };
                    drain_buf_iter(&mut holder);
                    match end_9__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                };
                Ok(())
            }
        }
    };
    prefix.truncate(saved as usize);
    end_1__
}

pub(crate) fn path_iterate_step(
    ast: &mut Ast,
    optional: bool,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if !detached.is_empty() {
        fail_invalid_path_iterate(&detached[0])?;
    }
    let saved = prefix.len() as u64;
    let end_10__ = 'defer_10: {
        let empty_det: [Value; 0] = [];
        match at_path {
            Value::List(items) => {
                for i in 0..items.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_10 Ok(());
                    }
                    prefix.push_grown(array_step(i as i64));
                    match path_continue(
                        ast,
                        pconts,
                        at,
                        prefix,
                        &items[i as usize],
                        &empty_det[..0],
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_10 Err(e),
                    };
                    prefix.truncate(saved as usize);
                }
                Ok(())
            }
            Value::Object(JsonObj { keys, values, .. }) => {
                for i in 0..keys.len() as u64 {
                    if path_target_done(ast, t_idx) {
                        break 'defer_10 Ok(());
                    }
                    prefix.push_grown(PathStep::Key(keys[i as usize].clone()));
                    match path_continue(
                        ast,
                        pconts,
                        at,
                        prefix,
                        &values[i as usize],
                        &empty_det[..0],
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_10 Err(e),
                    };
                    prefix.truncate(saved as usize);
                }
                Ok(())
            }
            _ => {
                if !optional {
                    match fail_iterate(at_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_10 Err(e),
                    };
                };
                Ok(())
            }
        }
    };
    prefix.truncate(saved as usize);
    end_10__
}

pub(crate) fn path_slice_after_start(
    ast: &mut Ast,
    slice_id: NodeId,
    next: NodeId,
    start_v: Value,
    to: Option<NodeId>,
    optional: bool,
    rev: &mut Vec<Projection>,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if !generated_arg(&ast.flow, to) {
        let mut ends = Vec::new();
        let end_13__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_13: {
            match to {
                Some(t_node) => {
                    if let Err(err) = path_subexpr_into(ast, t_node, at_path, detached, &mut ends) {
                        drop_value_iter(start_v);
                        break 'defer_13 rt::Flow::Return(Err(err));
                    }
                    if ends.is_empty() {
                        drop_value_iter(start_v);
                        break 'defer_13 rt::Flow::Return(Ok(()));
                    }
                }
                None => ends.push_grown(Value::Null),
            }
            let saved_rev = rev.len() as u64;
            let end_14__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_14: {
                rev.push_grown(slice_projection(
                    start_v,
                    ends.pop().expect("pop of an empty buffer"),
                    optional,
                ));
                match path_peel_brackets(
                    ast, next, rev, pconts, at, prefix, at_path, detached, t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_14 rt::Flow::Return(Err(e)),
                };
                break 'defer_14 rt::Flow::Return(Ok(()));
            };
            rev.truncate(saved_rev as usize);
            match end_14__ {
                rt::Flow::Return(v) => break 'defer_13 rt::Flow::Return(v),
            }
        };
        drain_buf_iter(&mut ends);
        match end_13__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let Some(to_node) = to else {
        drop_value_iter(start_v);
        return Ok(());
    };
    let start_slot = ast.binds.len() as u64;
    ast.binds.push_grown(start_v);
    let end_15__ = {
        path_stream_subexpr_with_rev(
            ast,
            slice_id,
            to_node,
            PathOpKind::SliceEnd {
                next,
                start_slot,
                optional,
            },
            rev,
            pconts,
            at,
            prefix,
            at_path,
            detached,
            t_idx,
        )
    };
    truncate_vec_values_iter(&mut ast.binds, start_slot);
    end_15__
}

/// Iteratively peels static steps and single-output brackets in O(1) call stack (preserving
/// 3,000+ deep `[$k][$k]...` chains), while streaming multi-output key/slice generators one
/// item at a time in jq's exact outer-bracket-first order without re-evaluating operands.
pub(crate) fn path_peel_brackets(
    ast: &mut Ast,
    start_target: NodeId,
    rev: &mut Vec<Projection>,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    let saved_rev = rev.len() as u64;
    let end_16__ = 'defer_16: {
        let mut target = start_target;
        loop {
            if path_target_done(ast, t_idx) {
                break 'defer_16 Ok(());
            }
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
                Node::DynIndex {
                    target: next,
                    key,
                    optional,
                } => {
                    if !multiple(&ast.flow, key) {
                        let mut k_buf = Vec::new();
                        let end_18__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            rt::Jump,
                        > = 'defer_18: {
                            match path_subexpr_into(ast, key, at_path, detached, &mut k_buf) {
                                Ok(v) => v,
                                Err(e) => break 'defer_18 rt::Flow::Return(Err(e)),
                            };
                            if k_buf.is_empty() {
                                break 'defer_18 rt::Flow::Return(Ok(()));
                            }
                            rev.push_grown(Projection::At {
                                step: dynamic_step(&k_buf[0]),
                                optional,
                            });
                            target = next;
                            break 'defer_18 rt::Flow::Loop(rt::Jump::Continue);
                        };
                        drain_buf_iter(&mut k_buf);
                        match end_18__ {
                            rt::Flow::Return(v) => break 'defer_16 v,
                            rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                            rt::Flow::Loop(rt::Jump::Continue) => continue,
                        }
                    }
                    match path_stream_subexpr_with_rev(
                        ast,
                        target,
                        key,
                        PathOpKind::BracketKey { next, optional },
                        rev,
                        pconts,
                        at,
                        prefix,
                        at_path,
                        detached,
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e),
                    };
                    break 'defer_16 Ok(());
                }
                Node::DynSlice {
                    target: next,
                    from,
                    to,
                    optional,
                } => {
                    if !generated_arg(&ast.flow, from) && !generated_arg(&ast.flow, to) {
                        let mut starts = Vec::new();
                        let end_19__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            rt::Jump,
                        > = 'defer_19: {
                            match from {
                                Some(f_node) => {
                                    match path_subexpr_into(
                                        ast,
                                        f_node,
                                        at_path,
                                        detached,
                                        &mut starts,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_19 rt::Flow::Return(Err(e)),
                                    };
                                    if starts.is_empty() {
                                        break 'defer_19 rt::Flow::Return(Ok(()));
                                    }
                                }
                                None => starts.push_grown(Value::Null),
                            }
                            let mut ends = Vec::new();
                            let end_20__: rt::Flow<
                                std::convert::Infallible,
                                _,
                                std::convert::Infallible,
                                rt::Jump,
                            > = 'defer_20: {
                                match to {
                                    Some(t_node) => {
                                        match path_subexpr_into(
                                            ast, t_node, at_path, detached, &mut ends,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_20 rt::Flow::Return(Err(e)),
                                        };
                                        if ends.is_empty() {
                                            break 'defer_20 rt::Flow::Return(Ok(()));
                                        }
                                    }
                                    None => ends.push_grown(Value::Null),
                                }
                                rev.push_grown(slice_projection(
                                    starts.pop().expect("pop of an empty buffer"),
                                    ends.pop().expect("pop of an empty buffer"),
                                    optional,
                                ));
                                target = next;
                                break 'defer_20 rt::Flow::Loop(rt::Jump::Continue);
                            };
                            drain_buf_iter(&mut ends);
                            match end_20__ {
                                rt::Flow::Return(v) => break 'defer_19 rt::Flow::Return(v),
                                rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                                rt::Flow::Loop(rt::Jump::Continue) => {
                                    break 'defer_19 rt::Flow::Loop(rt::Jump::Continue);
                                }
                            }
                        };
                        drain_buf_iter(&mut starts);
                        match end_19__ {
                            rt::Flow::Return(v) => break 'defer_16 v,
                            rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                            rt::Flow::Loop(rt::Jump::Continue) => continue,
                        }
                    }
                    if !generated_arg(&ast.flow, from) {
                        let mut starts = Vec::new();
                        let end_21__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_21: {
                            match from {
                                Some(f_node) => {
                                    match path_subexpr_into(
                                        ast,
                                        f_node,
                                        at_path,
                                        detached,
                                        &mut starts,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                                    };
                                    if starts.is_empty() {
                                        break 'defer_21 rt::Flow::Return(Ok(()));
                                    }
                                }
                                None => starts.push_grown(Value::Null),
                            }
                            match path_slice_after_start(
                                ast,
                                target,
                                next,
                                starts.pop().expect("pop of an empty buffer"),
                                to,
                                optional,
                                rev,
                                pconts,
                                at,
                                prefix,
                                at_path,
                                detached,
                                t_idx,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                            };
                            break 'defer_21 rt::Flow::Return(Ok(()));
                        };
                        drain_buf_iter(&mut starts);
                        match end_21__ {
                            rt::Flow::Return(v) => break 'defer_16 v,
                        }
                    }
                    let Some(from_node) = from else {
                        break 'defer_16 Ok(());
                    };
                    match path_stream_subexpr_with_rev(
                        ast,
                        target,
                        from_node,
                        PathOpKind::SliceStart { next, to, optional },
                        rev,
                        pconts,
                        at,
                        prefix,
                        at_path,
                        detached,
                        t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e),
                    };
                    break 'defer_16 Ok(());
                }
                _ => break,
            }
        }
        if matches!(ast.nodes[target.raw as usize], Node::Identity) && rev.len() == 1 {
            match &rev[0] {
                Projection::At { step, optional } => {
                    match path_step_single(
                        ast, step, *optional, pconts, at, prefix, at_path, detached, t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e),
                    };
                    break 'defer_16 Ok(());
                }
                Projection::Each(optional) => {
                    match path_iterate_step(
                        ast, *optional, pconts, at, prefix, at_path, detached, t_idx,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e),
                    };
                    break 'defer_16 Ok(());
                }
            }
        }
        let rev_len = rev.len() as u64;
        let saved_proj = ast.path_targets[t_idx as usize].projections.len() as u64;
        ast.path_targets[t_idx as usize]
            .projections
            .push_grown(rt::clone_vec(rev));
        let end_22__ = {
            let next = pconts_prefix(
                PathCont {
                    id: target,
                    env: ast.cur,
                    kind: PathContKind::Project {
                        proj_id: saved_proj,
                        rev_at: rev_len,
                    },
                },
                pconts,
                at,
            );
            path_stage_at(ast, target, &next, 0, prefix, at_path, detached, t_idx)
        };
        ast.path_targets[t_idx as usize]
            .projections
            .truncate(saved_proj as usize);
        end_22__
    };
    rev.truncate(saved_rev as usize);
    end_16__
}

pub(crate) fn path_dynamic(
    ast: &mut Ast,
    id: NodeId,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    if let Node::DynIndex {
        target: tgt,
        key,
        optional,
    } = ast.nodes[id.raw as usize]
        && matches!(ast.nodes[tgt.raw as usize], Node::Identity)
        && !multiple(&ast.flow, key)
    {
        let mut k_buf = Vec::new();
        let end_23__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_23: {
            if !detached.is_empty() {
                match eval_into(ast, key, &detached[0], &mut k_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                };
                if k_buf.is_empty() {
                    break 'defer_23 rt::Flow::Return(Ok(()));
                }
                match fail_invalid_path_access(&dynamic_step(&k_buf[0]), &detached[0]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                };
            }
            match eval_into(ast, key, at_path, &mut k_buf) {
                Ok(v) => v,
                Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
            };
            let empty_det: [Value; 0] = [];
            for i in 0..k_buf.len() as u64 {
                if path_target_done(ast, t_idx) {
                    break 'defer_23 rt::Flow::Return(Ok(()));
                }
                match path_step_single(
                    ast,
                    &dynamic_step(&k_buf[i as usize]),
                    optional,
                    pconts,
                    at,
                    prefix,
                    at_path,
                    &empty_det[..0],
                    t_idx,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                };
            }
            break 'defer_23 rt::Flow::Return(Ok(()));
        };
        drain_buf_iter(&mut k_buf);
        match end_23__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut rev: Vec<Projection> = Vec::new();
    path_peel_brackets(
        ast, id, &mut rev, pconts, at, prefix, at_path, detached, t_idx,
    )
}
