//! `apps/bjq/paths/continuation.blood`.
use crate::*;

pub(crate) fn path_stage_borrow_next(
    ast: &mut Ast,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    t_idx: u64,
) -> Result<(), Fault> {
    let next = pconts[at as usize];
    let prev = ast.cur;
    ast.cur = next.env;
    let end_1__ = {
        ast.path_borrows += 1;
        let end_2__ = {
            let empty_det: [Value; 0] = [];
            path_stage_at(
                ast,
                next.id,
                pconts,
                at + 1,
                prefix,
                at_path,
                &empty_det[..0],
                t_idx,
            )
        };
        ast.path_borrows -= 1;
        end_2__
    };
    ast.cur = prev;
    end_1__
}

/// A diagnostic filter observes the value flowing through the pipe.
/// It neither replaces that value nor changes the selected path.
pub(crate) fn path_diagnostic(
    ast: &mut Ast,
    op: Builtin,
    arg: Option<NodeId>,
    v: &Value,
) -> Result<(), Fault> {
    if matches!(op, Builtin::Stderr) {
        emit_stderr(ast, v);
        Ok(())
    } else {
        emit_debug(ast, arg, v)
    }
}

/// Runs the remaining path continuations `pconts[at..]` without cloning `at_path`:
/// `cur_box` stays empty until a slice or deep (`>= MAX_BORROW_PIPE_DEPTH`) step owns a child.
pub(crate) fn path_continue(
    ast: &mut Ast,
    pconts: &Vec<PathCont>,
    at: u64,
    prefix: &mut Vec<PathStep>,
    at_path: &Value,
    detached: &[Value],
    t_idx: u64,
) -> Result<(), Fault> {
    path_continue_at(ast, pconts, at, prefix, at_path, detached, t_idx)
}

pub(crate) fn path_continue_at(
    ast: &mut Ast,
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
    if at >= pconts.len() as u64 {
        if !detached.is_empty() {
            fail_invalid_path_result(&detached[0])?;
        }
        path_target_emit(ast, prefix, t_idx)?;
        return Ok(());
    }
    let saved_prefix = prefix.len() as u64;
    let end_3__ = {
        let mut cur_box = Vec::new();
        let mut det_box = Vec::new();
        if !detached.is_empty() {
            det_box.push_grown(clone_value(&detached[0]));
        }
        let end_4__ = 'defer_4: {
            let mut cur_at = at;
            loop {
                if path_target_done(ast, t_idx) {
                    break 'defer_4 Ok(());
                }
                if cur_at >= pconts.len() as u64 {
                    if !det_box.is_empty() {
                        match fail_invalid_path_result(&det_box[0]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 Err(e),
                        };
                    }
                    match path_target_emit(ast, prefix, t_idx) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e),
                    };
                    break 'defer_4 Ok(());
                }
                let cont = pconts[cur_at as usize];
                let prev = ast.cur;
                ast.cur = cont.env;
                match cont.kind {
                    PathContKind::Step => {
                        // SAFETY: nothing here changes `nodes`.
                        match unsafe { rt::held(&ast.nodes[cont.id.raw as usize]) } {
                            Node::Identity => {
                                ast.cur = prev;
                                cur_at += 1;
                            }
                            Node::Call {
                                op: Builtin::Empty,
                                arg: None,
                            } => {
                                ast.cur = prev;
                                break 'defer_4 Ok(());
                            }
                            Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. } => {
                                let end_6__: rt::Flow<
                                    _,
                                    _,
                                    std::convert::Infallible,
                                    std::convert::Infallible,
                                > = 'defer_6: {
                                    rt::Flow::Value({
                                        match read_origin(ast, cont.id) {
                                            ReadOrigin::Input => {}
                                            ReadOrigin::Selected => drain_buf_iter(&mut det_box),
                                            _ => {
                                                let v = match read_direct(ast, cont.id) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_6 rt::Flow::Return(Err(e));
                                                    }
                                                };
                                                if cur_box.is_empty() {
                                                    set_detached_box(at_path, v, &mut det_box);
                                                } else {
                                                    set_detached_box(&cur_box[0], v, &mut det_box);
                                                }
                                            }
                                        }
                                        cur_at += 1;
                                    })
                                };
                                ast.cur = prev;
                                match end_6__ {
                                    rt::Flow::Value(()) => {}
                                    rt::Flow::Return(v) => break 'defer_4 v,
                                }
                            }
                            Node::Call { op, arg }
                                if matches!(*op, Builtin::Stderr | Builtin::Debug) =>
                            {
                                let end_7__: rt::Flow<
                                    _,
                                    _,
                                    std::convert::Infallible,
                                    std::convert::Infallible,
                                > = 'defer_7: {
                                    rt::Flow::Value({
                                        if !det_box.is_empty() {
                                            match path_diagnostic(ast, *op, *arg, &det_box[0]) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_7 rt::Flow::Return(Err(e)),
                                            };
                                        } else if cur_box.is_empty() {
                                            match path_diagnostic(ast, *op, *arg, at_path) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_7 rt::Flow::Return(Err(e)),
                                            };
                                        } else {
                                            match path_diagnostic(ast, *op, *arg, &cur_box[0]) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_7 rt::Flow::Return(Err(e)),
                                            };
                                        }
                                        cur_at += 1;
                                    })
                                };
                                ast.cur = prev;
                                match end_7__ {
                                    rt::Flow::Value(()) => {}
                                    rt::Flow::Return(v) => break 'defer_4 v,
                                }
                            }
                            Node::Field { name, optional } => {
                                ast.cur = prev;
                                if !det_box.is_empty() {
                                    match fail_invalid_path_access(
                                        &PathStep::Key(rt::owned(&name)),
                                        &det_box[0],
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e),
                                    };
                                }
                                if cur_at + 1 >= pconts.len() as u64 {
                                    let shaped = if cur_box.is_empty() {
                                        matches!(at_path, Value::Object(_) | Value::Null)
                                    } else {
                                        matches!(cur_box[0], Value::Object(_) | Value::Null)
                                    };
                                    if shaped {
                                        prefix.push_grown(PathStep::Key(rt::owned(&name)));
                                        match path_target_emit(ast, prefix, t_idx) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_4 Err(e),
                                        };
                                    } else if !*optional {
                                        if cur_box.is_empty() {
                                            match fail_field(at_path, name) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_4 Err(e),
                                            };
                                        } else {
                                            match fail_field(&cur_box[0], name) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_4 Err(e),
                                            };
                                        }
                                    }
                                    break 'defer_4 Ok(());
                                }
                                if cur_box.is_empty() && ast.path_borrows < MAX_BORROW_PIPE_DEPTH {
                                    ast.path_borrows += 1;
                                    let end_8__: rt::Flow<
                                        std::convert::Infallible,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_8: {
                                        let empty_det: [Value; 0] = [];
                                        match at_path {
                                            Value::Object(obj) => {
                                                prefix.push_grown(PathStep::Key(rt::owned(&name)));
                                                match json_obj_find_idx(obj, name) {
                                                    Some(pos) => match path_continue_at(
                                                        ast,
                                                        pconts,
                                                        cur_at + 1,
                                                        prefix,
                                                        &obj.values[pos as usize],
                                                        &empty_det[..0],
                                                        t_idx,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_8 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    },
                                                    None => match path_continue_at(
                                                        ast,
                                                        pconts,
                                                        cur_at + 1,
                                                        prefix,
                                                        &Value::Null,
                                                        &empty_det[..0],
                                                        t_idx,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_8 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    },
                                                }
                                            }
                                            Value::Null => {
                                                prefix.push_grown(PathStep::Key(rt::owned(&name)));
                                                match path_continue_at(
                                                    ast,
                                                    pconts,
                                                    cur_at + 1,
                                                    prefix,
                                                    &Value::Null,
                                                    &empty_det[..0],
                                                    t_idx,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_8 rt::Flow::Return(Err(e));
                                                    }
                                                };
                                            }
                                            _ => {
                                                if !*optional {
                                                    match fail_field(at_path, name) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_8 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    };
                                                }
                                            }
                                        }
                                        break 'defer_8 rt::Flow::Return(Ok(()));
                                    };
                                    ast.path_borrows -= 1;
                                    match end_8__ {
                                        rt::Flow::Return(v) => break 'defer_4 v,
                                    }
                                }
                                let step = PathStep::Key(rt::owned(&name));
                                if !(match step_owned_box(at_path, &mut cur_box, &step, *optional) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e),
                                }) {
                                    break 'defer_4 Ok(());
                                }
                                prefix.push_grown(step);
                                cur_at += 1;
                            }
                            Node::Index { index, optional } => {
                                ast.cur = prev;
                                let step = array_step(*index);
                                if !det_box.is_empty() {
                                    match fail_invalid_path_access(&step, &det_box[0]) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e),
                                    };
                                }
                                if cur_at + 1 >= pconts.len() as u64 {
                                    let shaped = if cur_box.is_empty() {
                                        matches!(at_path, Value::List(_) | Value::Null)
                                    } else {
                                        matches!(cur_box[0], Value::List(_) | Value::Null)
                                    };
                                    if shaped {
                                        prefix.push_grown(step);
                                        match path_target_emit(ast, prefix, t_idx) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_4 Err(e),
                                        };
                                    } else if !*optional {
                                        if cur_box.is_empty() {
                                            match fail_index_i64(at_path, *index) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_4 Err(e),
                                            };
                                        } else {
                                            match fail_index_i64(&cur_box[0], *index) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_4 Err(e),
                                            };
                                        }
                                    }
                                    break 'defer_4 Ok(());
                                }
                                if cur_box.is_empty() && ast.path_borrows < MAX_BORROW_PIPE_DEPTH {
                                    ast.path_borrows += 1;
                                    let end_9__: rt::Flow<
                                        std::convert::Infallible,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_9: {
                                        let empty_det: [Value; 0] = [];
                                        match at_path {
                                            Value::List(items) => {
                                                prefix.push_grown(step);
                                                match resolve_index(items.len() as u64, *index) {
                                                    Some(pos) => match path_continue_at(
                                                        ast,
                                                        pconts,
                                                        cur_at + 1,
                                                        prefix,
                                                        &items[pos as usize],
                                                        &empty_det[..0],
                                                        t_idx,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_9 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    },
                                                    None => match path_continue_at(
                                                        ast,
                                                        pconts,
                                                        cur_at + 1,
                                                        prefix,
                                                        &Value::Null,
                                                        &empty_det[..0],
                                                        t_idx,
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_9 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    },
                                                }
                                            }
                                            Value::Null => {
                                                prefix.push_grown(step);
                                                match path_continue_at(
                                                    ast,
                                                    pconts,
                                                    cur_at + 1,
                                                    prefix,
                                                    &Value::Null,
                                                    &empty_det[..0],
                                                    t_idx,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_9 rt::Flow::Return(Err(e));
                                                    }
                                                };
                                            }
                                            _ => {
                                                if !*optional {
                                                    match fail_index_i64(at_path, *index) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_9 rt::Flow::Return(Err(
                                                                e,
                                                            ));
                                                        }
                                                    };
                                                }
                                            }
                                        }
                                        break 'defer_9 rt::Flow::Return(Ok(()));
                                    };
                                    ast.path_borrows -= 1;
                                    match end_9__ {
                                        rt::Flow::Return(v) => break 'defer_4 v,
                                    }
                                }
                                if !(match step_owned_box(at_path, &mut cur_box, &step, *optional) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e),
                                }) {
                                    break 'defer_4 Ok(());
                                }
                                prefix.push_grown(step);
                                cur_at += 1;
                            }
                            Node::Slice { from, to, optional } => {
                                ast.cur = prev;
                                let step = range_step(*from, *to);
                                if !det_box.is_empty() {
                                    match fail_invalid_path_access(&step, &det_box[0]) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e),
                                    };
                                }
                                if !(match step_owned_box(at_path, &mut cur_box, &step, *optional) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e),
                                }) {
                                    break 'defer_4 Ok(());
                                }
                                prefix.push_grown(step);
                                cur_at += 1;
                            }
                            _ => {
                                let end_10__: rt::Flow<
                                    std::convert::Infallible,
                                    _,
                                    std::convert::Infallible,
                                    std::convert::Infallible,
                                > = 'defer_10: {
                                    // Generator frames stay live while the rest of the
                                    // pipe runs. Count them like a recursive filter call.
                                    if ast.depth + 3 > ast.max_depth {
                                        break 'defer_10 rt::Flow::Return(Err(runtime(
                                            "recursion limit exceeded",
                                        )));
                                    }
                                    ast.depth += 3;
                                    let end_11__: rt::Flow<
                                        std::convert::Infallible,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_11: {
                                        if cur_box.is_empty() {
                                            match path_stage_at(
                                                ast,
                                                cont.id,
                                                pconts,
                                                cur_at + 1,
                                                prefix,
                                                at_path,
                                                &det_box,
                                                t_idx,
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_11 rt::Flow::Return(Err(e)),
                                            };
                                        } else {
                                            match path_stage_at(
                                                ast,
                                                cont.id,
                                                pconts,
                                                cur_at + 1,
                                                prefix,
                                                &cur_box[0],
                                                &det_box,
                                                t_idx,
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_11 rt::Flow::Return(Err(e)),
                                            };
                                        }
                                        break 'defer_11 rt::Flow::Return(Ok(()));
                                    };
                                    ast.depth -= 3;
                                    match end_11__ {
                                        rt::Flow::Return(v) => break 'defer_10 rt::Flow::Return(v),
                                    }
                                };
                                ast.cur = prev;
                                match end_10__ {
                                    rt::Flow::Return(v) => break 'defer_4 v,
                                }
                            }
                        }
                    }
                    PathContKind::TryExit(token) => {
                        let end_12__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_12: {
                            if ast.depth + 2 > ast.max_depth {
                                break 'defer_12 rt::Flow::Return(Err(runtime(
                                    "recursion limit exceeded",
                                )));
                            }
                            ast.depth += 2;
                            let end_13__: rt::Flow<
                                std::convert::Infallible,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_13: {
                                match 'try_14: {
                                    if cur_box.is_empty() {
                                        match path_continue_at(
                                            ast,
                                            pconts,
                                            cur_at + 1,
                                            prefix,
                                            at_path,
                                            &det_box,
                                            t_idx,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_14 Err(e),
                                        };
                                    } else {
                                        match path_continue_at(
                                            ast,
                                            pconts,
                                            cur_at + 1,
                                            prefix,
                                            &cur_box[0],
                                            &det_box,
                                            t_idx,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_14 Err(e),
                                        };
                                    }
                                    Ok(())
                                } {
                                    Ok(()) => {}
                                    Err(Fault {
                                        kind: FaultKind::Runtime,
                                        msg,
                                        path,
                                    }) => {
                                        if !ast.path_targets[t_idx as usize].escaped {
                                            match ast.try_escape {
                                                Some(e) => {
                                                    if token < e {
                                                        ast.try_escape = Some(token);
                                                    }
                                                }
                                                None => {
                                                    ast.try_escape = Some(token);
                                                }
                                            }
                                        }
                                        break 'defer_13 rt::Flow::Return(Err(Fault {
                                            kind: FaultKind::Runtime,
                                            msg,
                                            path,
                                        }));
                                    }
                                    Err(other) => break 'defer_13 rt::Flow::Return(Err(other)),
                                };
                                break 'defer_13 rt::Flow::Return(Ok(()));
                            };
                            ast.depth -= 2;
                            match end_13__ {
                                rt::Flow::Return(v) => break 'defer_12 rt::Flow::Return(v),
                            }
                        };
                        ast.cur = prev;
                        match end_12__ {
                            rt::Flow::Return(v) => break 'defer_4 v,
                        }
                    }
                    PathContKind::Alt(flag) => {
                        ast.cur = prev;
                        let ok = if !det_box.is_empty() {
                            truthy(&det_box[0])
                        } else if cur_box.is_empty() {
                            truthy(at_path)
                        } else {
                            truthy(&cur_box[0])
                        };
                        if !ok {
                            break 'defer_4 Ok(());
                        }
                        ast.alt_seen[flag as usize] = true;
                        cur_at += 1;
                    }
                    PathContKind::Take(slot) => {
                        let end_15__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_15: {
                            rt::Flow::Value({
                                if ast.counters[slot as usize] == 1 && ast.depth + 2 > ast.max_depth
                                {
                                    break 'defer_15 rt::Flow::Return(Err(runtime(
                                        "recursion limit exceeded",
                                    )));
                                }
                                ast.counters[slot as usize] -= 1;
                                if ast.counters[slot as usize] == 0 {
                                    ast.depth += 2;
                                    let end_16__: rt::Flow<
                                        std::convert::Infallible,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_16: {
                                        if let Err(err) = 'try_17: {
                                            if cur_box.is_empty() {
                                                match path_continue_at(
                                                    ast,
                                                    pconts,
                                                    cur_at + 1,
                                                    prefix,
                                                    at_path,
                                                    &det_box,
                                                    t_idx,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_17 Err(e),
                                                };
                                            } else {
                                                match path_continue_at(
                                                    ast,
                                                    pconts,
                                                    cur_at + 1,
                                                    prefix,
                                                    &cur_box[0],
                                                    &det_box,
                                                    t_idx,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_17 Err(e),
                                                };
                                            }
                                            Ok(())
                                        } {
                                            if !matches!(err.kind, FaultKind::Cut(_)) {
                                                ast.counters[slot as usize] = 1;
                                            }
                                            break 'defer_16 rt::Flow::Return(Err(err));
                                        }
                                        break 'defer_16 rt::Flow::Return(Err(cut(slot)));
                                    };
                                    ast.depth -= 2;
                                    match end_16__ {
                                        rt::Flow::Return(v) => break 'defer_15 rt::Flow::Return(v),
                                    }
                                }
                                cur_at += 1;
                            })
                        };
                        ast.cur = prev;
                        match end_15__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_4 v,
                        }
                    }
                    PathContKind::Skip { slot, want } => {
                        ast.cur = prev;
                        let seen = ast.counters[slot as usize];
                        ast.counters[slot as usize] = seen + 1;
                        if !limit_reached(seen, want) {
                            break 'defer_4 Ok(());
                        }
                        cur_at += 1;
                    }
                    PathContKind::BadCount(slot) => {
                        ast.cur = prev;
                        break 'defer_4 Err(arithmetic_fault(
                            &ast.binds[slot as usize],
                            &number_of(1.0),
                            "subtracted",
                        ));
                    }
                    PathContKind::Project { proj_id, rev_at } => {
                        ast.cur = prev;
                        let mut rem = rev_at;
                        let mut handed_off = false;
                        while rem > 0 {
                            let proj = ast.path_targets[t_idx as usize].projections
                                [proj_id as usize][(rem - 1) as usize]
                                .clone();
                            match &proj {
                                Projection::At { step, optional } => {
                                    if !det_box.is_empty() {
                                        match fail_invalid_path_access(step, &det_box[0]) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_4 Err(e),
                                        };
                                    }
                                    if rem == 1 && cur_at + 1 >= pconts.len() as u64 {
                                        if let PathStep::Key(name) = step {
                                            let shaped = if cur_box.is_empty() {
                                                matches!(at_path, Value::Object(_) | Value::Null)
                                            } else {
                                                matches!(cur_box[0], Value::Object(_) | Value::Null)
                                            };
                                            if shaped {
                                                prefix.push_grown(step.clone());
                                                match path_target_emit(ast, prefix, t_idx) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'defer_4 Err(e),
                                                };
                                            } else if !*optional {
                                                if cur_box.is_empty() {
                                                    match fail_field(at_path, name) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'defer_4 Err(e),
                                                    };
                                                } else {
                                                    match fail_field(&cur_box[0], name) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'defer_4 Err(e),
                                                    };
                                                }
                                            }
                                            break 'defer_4 Ok(());
                                        }
                                        if matches!(step, PathStep::Idx { .. } | PathStep::NaN) {
                                            let shaped = if cur_box.is_empty() {
                                                matches!(at_path, Value::List(_) | Value::Null)
                                            } else {
                                                matches!(cur_box[0], Value::List(_) | Value::Null)
                                            };
                                            if shaped {
                                                prefix.push_grown(step.clone());
                                                match path_target_emit(ast, prefix, t_idx) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'defer_4 Err(e),
                                                };
                                            } else if !*optional {
                                                if cur_box.is_empty() {
                                                    match fail_index_step(at_path, step) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'defer_4 Err(e),
                                                    };
                                                } else {
                                                    match fail_index_step(&cur_box[0], step) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'defer_4 Err(e),
                                                    };
                                                }
                                            }
                                            break 'defer_4 Ok(());
                                        }
                                    }
                                    if !(match step_owned_box(
                                        at_path,
                                        &mut cur_box,
                                        step,
                                        *optional,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 Err(e),
                                    }) {
                                        break 'defer_4 Ok(());
                                    }
                                    prefix.push_grown(step.clone());
                                    rem -= 1;
                                }
                                Projection::Each(optional) => {
                                    let end_19__: rt::Flow<
                                        std::convert::Infallible,
                                        _,
                                        std::convert::Infallible,
                                        rt::Jump,
                                    > = 'defer_19: {
                                        let next_conts_own__;
                                        let next_conts: &Vec<PathCont> = if rem > 1 {
                                            next_conts_own__ = pconts_prefix(
                                                PathCont {
                                                    id: cont.id,
                                                    env: cont.env,
                                                    kind: PathContKind::Project {
                                                        proj_id,
                                                        rev_at: rem - 1,
                                                    },
                                                },
                                                pconts,
                                                cur_at + 1,
                                            );
                                            &next_conts_own__
                                        } else {
                                            pconts
                                        };
                                        let next_at = if rem > 1 { 0u64 } else { cur_at + 1 };
                                        if cur_box.is_empty() {
                                            match path_iterate_step(
                                                ast, *optional, next_conts, next_at, prefix,
                                                at_path, &det_box, t_idx,
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_19 rt::Flow::Return(Err(e)),
                                            };
                                        } else {
                                            match path_iterate_step(
                                                ast,
                                                *optional,
                                                next_conts,
                                                next_at,
                                                prefix,
                                                &cur_box[0],
                                                &det_box,
                                                t_idx,
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => break 'defer_19 rt::Flow::Return(Err(e)),
                                            };
                                        }
                                        handed_off = true;
                                        break 'defer_19 rt::Flow::Loop(rt::Jump::Break);
                                    };
                                    ast.cur = prev;
                                    match end_19__ {
                                        rt::Flow::Return(v) => break 'defer_4 v,
                                        rt::Flow::Loop(rt::Jump::Break) => break,
                                        rt::Flow::Loop(rt::Jump::Continue) => continue,
                                    }
                                }
                            }
                        }
                        if handed_off {
                            break 'defer_4 Ok(());
                        }
                        cur_at += 1;
                    }
                    PathContKind::WhileNext { cond, update } => {
                        let end_20__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_20: {
                            if cur_box.is_empty() {
                                match path_while(
                                    ast,
                                    cont.id,
                                    cond,
                                    update,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    at_path,
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_20 rt::Flow::Return(Err(e)),
                                };
                            } else {
                                match path_while(
                                    ast,
                                    cont.id,
                                    cond,
                                    update,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    &cur_box[0],
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_20 rt::Flow::Return(Err(e)),
                                };
                            }
                            break 'defer_20 rt::Flow::Return(Ok(()));
                        };
                        ast.cur = prev;
                        match end_20__ {
                            rt::Flow::Return(v) => break 'defer_4 v,
                        }
                    }
                    PathContKind::UntilNext { cond, next } => {
                        let end_21__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_21: {
                            if cur_box.is_empty() {
                                match path_until(
                                    ast,
                                    cont.id,
                                    cond,
                                    next,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    at_path,
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                                };
                            } else {
                                match path_until(
                                    ast,
                                    cont.id,
                                    cond,
                                    next,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    &cur_box[0],
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                                };
                            }
                            break 'defer_21 rt::Flow::Return(Ok(()));
                        };
                        ast.cur = prev;
                        match end_21__ {
                            rt::Flow::Return(v) => break 'defer_4 v,
                        }
                    }
                    PathContKind::RecurseNext { step, cond } => {
                        let end_22__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_22: {
                            if cur_box.is_empty() {
                                match path_recurse_after(
                                    ast,
                                    cont.id,
                                    step,
                                    cond,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    at_path,
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
                                };
                            } else {
                                match path_recurse_after(
                                    ast,
                                    cont.id,
                                    step,
                                    cond,
                                    pconts,
                                    cur_at + 1,
                                    prefix,
                                    &cur_box[0],
                                    &det_box,
                                    t_idx,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
                                };
                            }
                            break 'defer_22 rt::Flow::Return(Ok(()));
                        };
                        ast.cur = prev;
                        match end_22__ {
                            rt::Flow::Return(v) => break 'defer_4 v,
                        }
                    }
                }
            }
        };
        {
            drain_buf_iter(&mut cur_box);
            drain_buf_iter(&mut det_box);
        }
        end_4__
    };
    prefix.truncate(saved_prefix as usize);
    end_3__
}
