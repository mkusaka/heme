//! `apps/bjq/eval/stage.blood`.
use crate::*;

/// Evaluates `id` against `v` and forwards everything it makes into the pipe position `at` of
/// `conts` (straight onto `sink` when `at` is past the end). Generators stream one value at a
/// time; every other node is evaluated once, unbounded, into a buffer of its own.
pub(crate) fn eval_stage_borrow_next(
    ast: &mut Ast,
    conts: &Vec<Cont>,
    at: u64,
    borrow_depth: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let next = conts[at as usize];
    let prev = ast.cur;
    ast.cur = next.env;
    let end_1__ =
        { eval_stage_limited_at(ast, next.id, conts, at + 1, borrow_depth + 1, v, stop, sink) };
    ast.cur = prev;
    end_1__
}

pub(crate) fn eval_stage_limited(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    eval_stage_limited_at(ast, id, conts, at, 0, v, stop, sink)
}

pub(crate) fn eval_stage_limited_at(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    borrow_depth: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        return Ok(());
    }
    if at < conts.len() as u64
        && matches!(conts[at as usize].kind, ContKind::Step)
        && (borrow_depth < MAX_BORROW_PIPE_DEPTH
            || (!ast.bind_memo.is_empty()
                && matches!(ast.nodes[id.raw as usize], Node::EnvVar { .. })))
    {
        match ast.nodes[id.raw as usize] {
            Node::Identity => {
                eval_stage_borrow_next(ast, conts, at, borrow_depth, v, stop, sink)?;
                return Ok(());
            }
            Node::Field { ref name, optional } => {
                match v {
                    Value::Object(obj) => match json_obj_find_idx(obj, name) {
                        Some(i) => eval_stage_borrow_next(
                            ast,
                            conts,
                            at,
                            borrow_depth,
                            &obj.values[i as usize],
                            stop,
                            sink,
                        )?,
                        None => eval_stage_borrow_next(
                            ast,
                            conts,
                            at,
                            borrow_depth,
                            &Value::Null,
                            stop,
                            sink,
                        )?,
                    },
                    Value::Null => eval_stage_borrow_next(
                        ast,
                        conts,
                        at,
                        borrow_depth,
                        &Value::Null,
                        stop,
                        sink,
                    )?,
                    _ => {
                        if !optional {
                            fail_field(v, name)?;
                        }
                    }
                }
                return Ok(());
            }
            Node::Index { index, optional } => {
                match v {
                    Value::List(items) => match resolve_index(items.len() as u64, index) {
                        Some(i) => eval_stage_borrow_next(
                            ast,
                            conts,
                            at,
                            borrow_depth,
                            &items[i as usize],
                            stop,
                            sink,
                        )?,
                        None => eval_stage_borrow_next(
                            ast,
                            conts,
                            at,
                            borrow_depth,
                            &Value::Null,
                            stop,
                            sink,
                        )?,
                    },
                    Value::Null => eval_stage_borrow_next(
                        ast,
                        conts,
                        at,
                        borrow_depth,
                        &Value::Null,
                        stop,
                        sink,
                    )?,
                    _ => {
                        if !optional {
                            fail_index_i64(v, index)?;
                        }
                    }
                }
                return Ok(());
            }
            Node::Var(..) | Node::EnvVar { .. } => {
                let (next_at, got) = eval_var_conts(ast, id, conts, at, borrow_depth)?;
                if let Some(val) = got {
                    if next_at >= conts.len() as u64 {
                        sink_push(sink, val)?;
                    } else {
                        eval_pipe_owned_limited(ast, conts, next_at, val, stop, sink)?;
                    }
                }
                return Ok(());
            }
            Node::Array(body) if !ast.effects && is_length_call(ast, conts[at as usize].id) => {
                let n = match body {
                    Some(b) => eval_count(ast, b, v)?,
                    None => 0,
                };
                let nv = Value::Number(Number { text: u64_text(n) });
                eval_pipe_owned_limited(ast, conts, at + 1, nv, stop, sink)?;
                return Ok(());
            }
            Node::Array(body) if !ast.effects && is_add_call(ast, conts[at as usize].id) => {
                let summed = eval_array_add(ast, body, v)?;
                eval_pipe_owned_limited(ast, conts, at + 1, summed, stop, sink)?;
                return Ok(());
            }
            Node::Call {
                op: Builtin::Map,
                arg: Some(f),
            } if !ast.effects && is_length_call(ast, conts[at as usize].id) => {
                let n = count_map(ast, f, v)?;
                let nv = Value::Number(Number { text: u64_text(n) });
                eval_pipe_owned_limited(ast, conts, at + 1, nv, stop, sink)?;
                return Ok(());
            }
            _ => {}
        }
    }
    if !ast.effects && at >= conts.len() as u64 && matches!(sink.mode, SinkMode::Add) {
        if try_eval_into_add_sink(ast, id, v, sink)? {
            return Ok(());
        }
    }
    if matches!(ast.flow[id.raw as usize], Flow::Product) {
        product_stage(ast, id, v, conts, at, stop, sink)?;
        return Ok(());
    }
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[id.raw as usize]) } {
        Node::Recurse => recurse_limited(ast, None, None, v, conts, at, stop, sink),
        Node::Regex(_) => product_stage(ast, id, v, conts, at, stop, sink),
        Node::Pipe { .. } => eval_pipe_node_limited(ast, id, conts, at, v, stop, sink),
        Node::Comma { left, right } => {
            if !matches!(ast.nodes[left.raw as usize], Node::Comma { .. }) {
                eval_stage_limited(ast, *left, conts, at, v, stop, sink)?;
                if !sink_reached(sink, stop) {
                    eval_stage_limited(ast, *right, conts, at, v, stop, sink)?;
                };
                Ok(())
            } else {
                let parts = comma_parts(ast, id);
                let mut i = parts.len() as u64;
                while i > 0 && !sink_reached(sink, stop) {
                    i -= 1;
                    eval_stage_limited(ast, parts[i as usize], conts, at, v, stop, sink)?;
                }
                Ok(())
            }
        }
        Node::Assign { path, op, rhs } => {
            if matches!(*op, AssignOp::Update)
                || (!ast.effects && !multiple(&ast.flow, *rhs) && can_eval_one_stage(ast, *rhs))
            {
                forward_whole(ast, id, conts, at, v, stop, sink)
            } else {
                let slot = ast.binds.len() as u64;
                ast.binds.push_grown(clone_value(v));
                let end_3__ = {
                    let next = conts_prefix(
                        Cont {
                            id,
                            env: ast.cur,
                            kind: ContKind::Assign {
                                path: *path,
                                op: *op,
                                slot,
                            },
                        },
                        conts,
                        at,
                    );
                    eval_stage_limited(ast, *rhs, &next, 0, v, stop, sink)
                };
                truncate_vec_values_iter(&mut ast.binds, slot);
                end_3__
            }
        }
        Node::Bind {
            expr,
            pattern,
            body,
        } => {
            if let Pattern::Var(slot) = pattern {
                if matches!(ast.nodes[expr.raw as usize], Node::Identity) {
                    let prev = ast.cur;
                    let memo_mark: u64 = ast.bind_memo.len() as u64;
                    let end_4__: rt::Flow<
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_4: {
                        let vars = bind_id_vars(ast, *slot, *body, v);
                        let frame = push_frame(ast, prev, vars, Vec::new());
                        let end_5__: rt::Flow<
                            std::convert::Infallible,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_5: {
                            match eval_stage_limited(ast, *body, conts, at, v, stop, sink) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e)),
                            };
                            break 'defer_5 rt::Flow::Return(Ok(()));
                        };
                        pop_frame(ast, frame, prev);
                        match end_5__ {
                            rt::Flow::Return(v) => break 'defer_4 rt::Flow::Return(v),
                        }
                    };
                    ast.bind_memo.truncate(memo_mark as usize);
                    match end_4__ {
                        rt::Flow::Return(v) => return v,
                    }
                }
                if !ast.effects && !multiple(&ast.flow, *expr) && can_eval_one_stage(ast, *expr) {
                    let Some(bv) = eval_one(ast, *expr, v)? else {
                        return Ok(());
                    };
                    let prev = ast.cur;
                    let frame =
                        push_frame(ast, prev, single_var_frame_owned(*slot, bv), Vec::new());
                    let end_6__: rt::Flow<
                        std::convert::Infallible,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_6: {
                        match eval_stage_limited(ast, *body, conts, at, v, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_6 rt::Flow::Return(Ok(()));
                    };
                    pop_frame(ast, frame, prev);
                    match end_6__ {
                        rt::Flow::Return(v) => return v,
                    }
                }
            }
            bind_stream_limited(ast, id, *expr, conts, at, v, stop, sink)
        }
        Node::Try { body, handler } => {
            // Only catch runtime faults thrown inside `body`; faults from downstream pipe stages
            // `conts[at..]` pass through `ContKind.TryExit` and re-fail immediately.
            let has_tail: bool = at < conts.len() as u64;
            let tok: u64 = if has_tail {
                ast.try_seq = ast.try_seq + 1;
                ast.try_seq
            } else {
                0
            };
            let caught: Option<Str> = match 'try_7: {
                if has_tail {
                    let body_conts = conts_prefix(
                        Cont {
                            id: *body,
                            env: ast.cur,
                            kind: ContKind::TryExit(tok),
                        },
                        conts,
                        at,
                    );
                    match eval_stage_limited(ast, *body, &body_conts, 0, v, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                } else {
                    match eval_stage_limited(ast, *body, conts, at, v, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
                Ok(None)
            } {
                Ok(v) => v,
                Err(Fault {
                    kind: FaultKind::Runtime,
                    msg,
                    path,
                }) => {
                    if has_tail {
                        if let Some(esc) = ast.try_escape
                            && esc <= tok
                        {
                            if esc == tok {
                                ast.try_escape = None;
                            }
                            return Err(Fault {
                                kind: FaultKind::Runtime,
                                msg: msg.clone(),
                                path: path.clone(),
                            });
                        }
                    }
                    Some(msg.clone())
                }
                Err(other) => {
                    if has_tail {
                        if let Some(esc) = ast.try_escape {
                            if esc == tok {
                                ast.try_escape = None;
                            }
                        }
                    }
                    return Err(other);
                }
            };
            if let Some(err_msg) = caught {
                if let Some(h) = *handler {
                    let arg = take_caught_arg(ast, err_msg);
                    if matches!(ast.nodes[h.raw as usize], Node::Identity) {
                        if sink_reached(sink, stop) {
                            drop_value_iter(arg);
                        } else if at >= conts.len() as u64 {
                            sink_push(sink, arg)?;
                        } else {
                            eval_pipe_owned_limited(ast, conts, at, arg, stop, sink)?;
                        }
                    } else {
                        let mut arg_scope = Scoped::new(arg, drop_value_iter);
                        let arg = &mut *arg_scope;
                        eval_stage_limited(ast, h, conts, at, arg, stop, sink)?;
                    }
                } else {
                    drop_opt_value_iter(take_error_value(ast));
                }
            };
            Ok(())
        }
        Node::Binary {
            op: BinOp::Alt,
            left,
            right,
        } => {
            let slot: u64 = ast.alt_seen.len() as u64;
            ast.alt_seen.push_grown(false);
            let alt_conts: Vec<Cont> = conts_prefix(
                Cont {
                    id: *left,
                    env: ast.cur,
                    kind: ContKind::Alt(slot),
                },
                conts,
                at,
            );
            let failed: Option<Fault> = match 'try_8: {
                match eval_stage_limited(ast, *left, &alt_conts, 0, v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, path }) => Some(Fault {
                    kind,
                    msg: msg.clone(),
                    path: path.clone(),
                }),
            };
            let seen: bool = ast.alt_seen[slot as usize];
            ast.alt_seen.truncate(slot as usize);
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            if !seen && !sink_reached(sink, stop) {
                eval_stage_limited(ast, *right, conts, at, v, stop, sink)?;
            };
            Ok(())
        }
        Node::CallUser { func, holder, args } => {
            if all_val_args_single(ast, *func, id) && (is_cheap_value(v) || !reads_dot_at(ast, id))
            {
                let start_in = if is_cheap_value(v) {
                    clone_value(v)
                } else {
                    Value::Null
                };
                eval_call_stage_iter(ast, id, start_in, conts, at, stop, sink)
            } else {
                let caller = ast.cur;
                let frame = open_call(ast, *holder, args)?;
                let end_9__ = { call_arguments(ast, *func, frame, 0, v, conts, at, stop, sink) };
                close_call(ast, frame, caller);
                end_9__
            }
        }
        Node::CallParam { holder, slot, .. } => {
            eval_call_param_limited(ast, *holder, *slot, conts, at, v, stop, sink)
        }
        Node::Iterate(optional) => {
            iterate_limited(ast, v, *optional, conts, at, borrow_depth, stop, sink)
        }
        Node::Foreach { .. } => foreach_stream_limited(ast, id, conts, at, v, stop, sink),
        Node::Reduce { .. } => reduce_stream_limited(ast, id, conts, at, v, stop, sink),
        Node::If { .. } => {
            let mut cur = id;
            loop {
                if let Node::If { cond, then, els } = ast.nodes[cur.raw as usize]
                    && !matches!(ast.flow[cur.raw as usize], Flow::Product)
                {
                    let Some(cv) = eval_one(ast, cond, v)? else {
                        return Ok(());
                    };
                    let ok = truthy(&cv);
                    drop_value_iter(cv);
                    cur = if ok { then } else { els };
                } else {
                    eval_stage_limited(ast, cur, conts, at, v, stop, sink)?;
                    return Ok(());
                }
            }
        }
        Node::Call { op, arg } => match *arg {
            Some(a) => match *op {
                Builtin::TruncateStream | Builtin::Fromstream => {
                    events_limited(ast, *op, a, v, conts, at, stop, sink)
                }
                Builtin::Path => named_paths_limited(ast, a, v, conts, at, stop, sink),
                Builtin::Paths => paths_limited(ast, Some(a), false, v, conts, at, stop, sink),
                Builtin::Select => select_limited(ast, a, v, conts, at, borrow_depth, stop, sink),
                Builtin::First => first_limited(ast, a, v, conts, at, stop, sink),
                Builtin::Isempty => isempty_limited(ast, a, v, conts, at, stop, sink),
                Builtin::Repeat => repeat_limited(ast, a, v, conts, at, stop, sink),
                Builtin::Combinations => combinations_by_limited(ast, a, v, conts, at, stop, sink),
                Builtin::Recurse => recurse_limited(ast, Some(a), None, v, conts, at, stop, sink),
                Builtin::Any | Builtin::All => {
                    let all_items: bool = matches!(*op, Builtin::All);
                    let mode: ProbeMode = if all_items {
                        ProbeMode::Falsey
                    } else {
                        ProbeMode::Truthy
                    };
                    let found: bool = quantifier_answer(ast, None, Some(a), mode, 0, v)?;
                    let answer: bool = if all_items { !found } else { found };
                    if !sink_reached(sink, stop) {
                        {
                            let out_v: Value = Value::Bool(answer);
                            eval_pipe_owned_limited(ast, conts, at, out_v, stop, sink)?;
                        }
                    };
                    Ok(())
                }
                Builtin::InStream => {
                    let found: bool = in_one_answer(ast, a, v)?;
                    if !sink_reached(sink, stop) {
                        {
                            let out_v: Value = Value::Bool(found);
                            eval_pipe_owned_limited(ast, conts, at, out_v, stop, sink)?;
                        }
                    };
                    Ok(())
                }
                _ => forward_whole(ast, id, conts, at, v, stop, sink),
            },
            None => match *op {
                Builtin::Tostream => tostream_limited(ast, v, conts, at, stop, sink),
                Builtin::Inputs => inputs_limited(ast, conts, at, stop, sink),
                Builtin::Empty => Ok(()),
                Builtin::Values => {
                    if !matches!(v, Value::Null) {
                        eval_pipe_limited(ast, conts, at, v, stop, sink)?;
                    };
                    Ok(())
                }
                Builtin::Paths | Builtin::LeafPaths => paths_limited(
                    ast,
                    None,
                    matches!(*op, Builtin::LeafPaths),
                    v,
                    conts,
                    at,
                    stop,
                    sink,
                ),
                Builtin::Combinations => combinations_limited(ast, v, None, conts, at, stop, sink),
                Builtin::Recurse => recurse_limited(ast, None, None, v, conts, at, stop, sink),
                Builtin::RecurseDown => recurse_limited(ast, None, None, v, conts, at, stop, sink),
                Builtin::Any | Builtin::All => {
                    let all_items: bool = matches!(*op, Builtin::All);
                    let mode: ProbeMode = if all_items {
                        ProbeMode::Falsey
                    } else {
                        ProbeMode::Truthy
                    };
                    let found: bool = quantifier_answer(ast, None, None, mode, 0, v)?;
                    let answer: bool = if all_items { !found } else { found };
                    if !sink_reached(sink, stop) {
                        {
                            let out_v: Value = Value::Bool(answer);
                            eval_pipe_owned_limited(ast, conts, at, out_v, stop, sink)?;
                        }
                    };
                    Ok(())
                }
                _ => forward_whole(ast, id, conts, at, v, stop, sink),
            },
        },
        Node::Call2 { op, a, b } => match *op {
            Builtin::Limit => limit_limited(ast, *a, *b, v, conts, at, stop, sink),
            Builtin::While => while_limited(ast, *a, *b, v, conts, at, stop, sink),
            Builtin::Until => until_limited(ast, *a, *b, v, conts, at, stop, sink),
            Builtin::Recurse => recurse_limited(ast, Some(*a), Some(*b), v, conts, at, stop, sink),
            Builtin::Skip => skip_by_limited(ast, *a, *b, v, conts, at, stop, sink),
            Builtin::Any | Builtin::All => {
                let all_items: bool = matches!(*op, Builtin::All);
                let mode: ProbeMode = if all_items {
                    ProbeMode::Falsey
                } else {
                    ProbeMode::Truthy
                };
                let found: bool = quantifier_answer(ast, Some(*a), Some(*b), mode, 0, v)?;
                let answer: bool = if all_items { !found } else { found };
                if !sink_reached(sink, stop) {
                    {
                        let out_v: Value = Value::Bool(answer);
                        eval_pipe_owned_limited(ast, conts, at, out_v, stop, sink)?;
                    }
                };
                Ok(())
            }
            Builtin::InStream => {
                let found: bool = in_two_answer(ast, *a, *b, v)?;
                if !sink_reached(sink, stop) {
                    {
                        let out_v: Value = Value::Bool(found);
                        eval_pipe_owned_limited(ast, conts, at, out_v, stop, sink)?;
                    }
                };
                Ok(())
            }
            _ => forward_whole(ast, id, conts, at, v, stop, sink),
        },
        Node::Call3 { op, a, b, c } => match *op {
            Builtin::JoinIndex => {
                join_stream_limited(ast, *a, *b, *c, None, v, conts, at, stop, sink)
            }
            _ => forward_whole(ast, id, conts, at, v, stop, sink),
        },
        Node::Call4 { op, a, b, c, d } => match *op {
            Builtin::JoinIndex => {
                join_stream_limited(ast, *a, *b, *c, Some(*d), v, conts, at, stop, sink)
            }
            _ => forward_whole(ast, id, conts, at, v, stop, sink),
        },
        _ => forward_whole(ast, id, conts, at, v, stop, sink),
    }
}

/// Hard cap on pending heap-trampoline frames and deferred comma branches so diverging
/// non-tail generator recursion faults cleanly instead of exhausting memory.
pub(crate) const MAX_HEAP_CALL_DEPTH: u64 = 4_194_304;

#[inline]
pub(crate) fn is_cheap_value(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(_) | Value::Number(_) => true,
        Value::Str(value) => value.len() <= 64,
        Value::List(_) | Value::Object(_) => false,
    }
}

#[inline]
pub(crate) fn is_pure_access_leaf(ast: &Ast, id: NodeId) -> bool {
    matches!(
        ast.nodes[id.raw as usize],
        Node::Identity | Node::Field { .. } | Node::Index { .. } | Node::Slice { .. }
    )
}

/// Bounded, exhaustive check (at most `budget` nodes) that `id`'s subtree contains no `.CallUser`
/// or `.CallParam`, so neither [[eval_one]] nor [[eval_owned_into]] can bypass
/// [[eval_call_stage_iter]]'s heap trampoline. `.Bind`, `.Reduce`, `.Foreach`, `.Regex`, `.Call3`,
/// `.Call4`, and `first(f)` also return `false` to stay on the stage evaluator.
pub(crate) fn stage_has_no_user_call(ast: &Ast, id: NodeId, budget: &mut u64) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match &ast.nodes[id.raw as usize] {
        Node::FreshLabel
        | Node::Identity
        | Node::Recurse
        | Node::Field { .. }
        | Node::Index { .. }
        | Node::Slice { .. }
        | Node::Iterate(_)
        | Node::Literal(_)
        | Node::Var(_)
        | Node::EnvVar { .. }
        | Node::Call { arg: None, .. } => true,
        Node::CallUser { .. }
        | Node::CallParam { .. }
        | Node::Bind { .. }
        | Node::Reduce { .. }
        | Node::Foreach { .. }
        | Node::Regex(_)
        | Node::Call3 { .. }
        | Node::Call4 { .. } => false,
        Node::Negate(a) | Node::Del(a) => stage_has_no_user_call(ast, *a, budget),
        Node::Array(body) => match *body {
            Some(b) => stage_has_no_user_call(ast, b, budget),
            None => true,
        },
        Node::Object(entries) => {
            for e in entries.iter() {
                if let Key::Expr(node) = &e.key
                    && !stage_has_no_user_call(ast, *node, budget)
                {
                    return false;
                }
                if !stage_has_no_user_call(ast, e.value, budget) {
                    return false;
                }
            }
            true
        }
        Node::Pipe { left: a, right: b }
        | Node::Comma { left: a, right: b }
        | Node::Binary {
            left: a, right: b, ..
        }
        | Node::DynIndex {
            target: a, key: b, ..
        }
        | Node::Assign {
            path: a, rhs: b, ..
        }
        | Node::Call2 { a, b, .. } => {
            stage_has_no_user_call(ast, *a, budget) && stage_has_no_user_call(ast, *b, budget)
        }
        Node::DynSlice {
            target, from, to, ..
        } => {
            stage_has_no_user_call(ast, *target, budget)
                && (match *from {
                    Some(f) => stage_has_no_user_call(ast, f, budget),
                    None => true,
                })
                && (match *to {
                    Some(t) => stage_has_no_user_call(ast, t, budget),
                    None => true,
                })
        }
        Node::If { cond, then, els } => {
            stage_has_no_user_call(ast, *cond, budget)
                && stage_has_no_user_call(ast, *then, budget)
                && stage_has_no_user_call(ast, *els, budget)
        }
        Node::Try { body, handler } => {
            stage_has_no_user_call(ast, *body, budget)
                && (match *handler {
                    Some(h) => stage_has_no_user_call(ast, h, budget),
                    None => true,
                })
        }
        Node::Call { op, arg: Some(a) } => {
            !matches!(*op, Builtin::First) && stage_has_no_user_call(ast, *a, budget)
        }
    }
}

/// Returns `true` when evaluating a `Flow.Single` node through [[eval_one]] or [[eval_owned_into]]
/// cannot bypass [[eval_call_stage_iter]]'s heap trampoline.
#[inline]
pub(crate) fn can_eval_one_stage(ast: &Ast, id: NodeId) -> bool {
    if ast.funcs.is_empty() {
        return true;
    }
    let mut budget: u64 = 32;
    stage_has_no_user_call(ast, id, &mut budget)
}

/// Evaluates a single-value pipe LHS against an owned non-cheap input, moving through
/// `.Field`/`.Index`/`.Slice` chains (including `parse_brackets`'s `Pipe(Identity, ...)` wrapper
/// for `.[0]`, `.[a:b]`, `.["k"]`, and `.a.b`) without cloning intermediate containers.
pub(crate) fn eval_pipe_lhs_owned(
    ast: &mut Ast,
    left: NodeId,
    input: Value,
    scratch: &mut Vec<Value>,
) -> Result<Option<Value>, Fault> {
    if is_pure_access_leaf(ast, left) {
        return pure_step_owned(ast, left, input);
    }
    if matches!(ast.nodes[left.raw as usize], Node::Pipe { .. }) {
        let steps = flatten_pipe(ast, left);
        'find_12: {
            for &s in steps.iter() {
                if !is_pure_access_leaf(ast, s) {
                    break 'find_12;
                }
            }
            let mut cur = input;
            let mut i = steps.len() as u64;
            while i > 0 {
                i -= 1;
                let step_in = std::mem::replace(&mut cur, Value::Null);
                let Some(next) = pure_step_owned(ast, steps[i as usize], step_in)? else {
                    return Ok(None);
                };
                cur = next;
            }
            return Ok(Some(cur));
        }
    }
    eval_owned_into(ast, left, input, scratch)?;
    if scratch.is_empty() {
        Ok(None)
    } else {
        Ok(Some(scratch.pop().expect("pop of an empty buffer")))
    }
}

#[derive(Debug)]
pub(crate) enum StageWork {
    Eval {
        id: NodeId,
        env: u64,
        depth: u64,
        prog: u64,
        input: Value,
    },
    Close(u64),
}

pub(crate) fn drain_stage_work(work: &mut Vec<StageWork>) {
    while !work.is_empty() {
        match work.pop().expect("pop of an empty buffer") {
            StageWork::Eval { input, .. } => drop_value_iter(input),
            StageWork::Close(_) => {}
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PipeEdge {
    First,
    Last,
}

/// Returns the first (or last) non-`Identity` step of an unflattened `Node.Pipe` subtree, matching
/// [[flatten_pipe]]'s associativity and `Identity` stripping in O(1) call stack (allocating only
/// when a nested `Pipe` sits on the chosen edge with a non-`Identity` fallback sibling).
pub(crate) fn pipe_edge_step(ast: &Ast, start: NodeId, edge: PipeEdge) -> Option<NodeId> {
    let mut cur = start;
    let mut stack: Vec<NodeId> = Vec::new();
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Pipe { left, right } => {
                let (primary, fallback) = match edge {
                    PipeEdge::First => (*left, *right),
                    PipeEdge::Last => (*right, *left),
                };
                if matches!(ast.nodes[primary.raw as usize], Node::Identity) {
                    cur = fallback;
                } else if matches!(ast.nodes[primary.raw as usize], Node::Pipe { .. }) {
                    if !matches!(ast.nodes[fallback.raw as usize], Node::Identity) {
                        stack.push_grown(fallback);
                    }
                    cur = primary;
                } else {
                    return Some(primary);
                }
            }
            Node::Identity => {
                cur = match stack.pop().ok_or(NotFound {}) {
                    Ok(v) => v,
                    Err(_) => return None,
                };
            }
            _ => return Some(cur),
        }
    }
}

/// Whether an unflattened `Node.Pipe` subtree ends with a `.Var`/`.EnvVar` followed by zero or
/// more `.Identity`/`.Field`/`.Index` steps in O(1) call stack (zero allocations on
/// left-associated pipes).
pub(crate) fn pipe_ends_var_chain(ast: &Ast, start: NodeId) -> bool {
    let mut cur = start;
    let mut stack: Vec<NodeId> = Vec::new();
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Var(_) | Node::EnvVar { .. } => return true,
            Node::Identity | Node::Field { .. } | Node::Index { .. } => {
                cur = match stack.pop().ok_or(NotFound {}) {
                    Ok(v) => v,
                    Err(_) => return false,
                };
            }
            Node::Pipe { left, right } => match ast.nodes[right.raw as usize] {
                Node::Var(_) | Node::EnvVar { .. } => return true,
                Node::Identity | Node::Field { .. } | Node::Index { .. } => {
                    cur = *left;
                }
                Node::Pipe { .. } => {
                    if !matches!(ast.nodes[left.raw as usize], Node::Identity) {
                        stack.push_grown(*left);
                    }
                    cur = *right;
                }
                _ => return false,
            },
            _ => return false,
        }
    }
}

/// Returns the index of the `.Var`/`.EnvVar` when `steps[1..]` (reverse execution order,
/// `Identity`-stripped) ends with one followed by zero or more `.Field`/`.Index` projections.
pub(crate) fn steps_end_var_chain(ast: &Ast, steps: &[NodeId]) -> Option<u64> {
    for i in 1..steps.len() as u64 {
        match ast.nodes[steps[i as usize].raw as usize] {
            Node::Var(_) | Node::EnvVar { .. } => return Some(i),
            Node::Field { .. } | Node::Index { .. } => {}
            _ => return None,
        }
    }
    None
}

/// Whether splitting an unflattened `left | right` pipe in [[eval_call_stage_iter]] would sever a
/// fused `length`/`add` pair or a borrowed `.Var`/`.EnvVar` chain across the boundary (including
/// when `right` is all-`Identity` and `conts[at]` is the next `.Step`).
pub(crate) fn pipe_splits_fused_pair(
    ast: &Ast,
    left: NodeId,
    right: NodeId,
    conts: &Vec<Cont>,
    at: u64,
) -> bool {
    if !matches!(
        ast.nodes[right.raw as usize],
        Node::Pipe { .. } | Node::Identity
    ) && !is_add_call(ast, right)
        && !is_var_chain_rhs(ast, right)
    {
        return false;
    }
    let Some(lhs) = pipe_edge_step(ast, left, PipeEdge::Last) else {
        return false;
    };
    let lhs_count = is_fused_count_step(ast, lhs);
    let lhs_var = matches!(
        ast.nodes[lhs.raw as usize],
        Node::Var(_) | Node::EnvVar { .. }
    ) || (matches!(
        ast.nodes[lhs.raw as usize],
        Node::Field { .. } | Node::Index { .. }
    ) && pipe_ends_var_chain(ast, left));
    if !lhs_count && !lhs_var {
        return false;
    }
    match pipe_edge_step(ast, right, PipeEdge::First) {
        Some(rhs) => {
            (lhs_count && is_fused_pipe_pair(ast, lhs, rhs))
                || (lhs_var && is_var_chain_rhs(ast, rhs))
        }
        None => {
            (lhs_count
                && at < conts.len() as u64
                && matches!(conts[at as usize].kind, ContKind::Step)
                && is_fused_pipe_pair(ast, lhs, conts[at as usize].id))
                || (lhs_var && cont_continues_var_chain(ast, conts, at))
        }
    }
}

/// Iterative heap-stack driver for streamed user calls whose value parameters are `Flow.Single`
/// and whose entry input is cheap or unused (container-reading recursion stays borrowed above).
/// Keeps `Comma`, `If`, scalar-LHS `Pipe`, scalar `Bind`, and nested `CallUser` steps in O(1)
/// native stack with tail-frame reuse, delegating all other nodes to [[eval_stage_limited_at]].
pub(crate) fn eval_call_stage_iter(
    ast: &mut Ast,
    start_id: NodeId,
    start_in: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if ast.depth >= ast.max_depth {
        drop_value_iter(start_in);
        return Err(runtime("recursion limit exceeded"));
    }
    let base_frames = ast.frames.len() as u64;
    let base_cur = ast.cur;
    let base_depth = ast.depth;
    ast.depth += 1;
    let mut work: Vec<StageWork> = Vec::new();
    let mut scratch = Vec::new();
    let mut cur_id = start_id;
    let mut cur_env = base_cur;
    let mut cur_in = start_in;
    let mut have_cur = true;
    let bounded = matches!(stop, Some(_)) || has_take_cont(conts, at);
    // Logical call-chain depth (since entry, or since this branch last saw outer-bound progress),
    // saved per deferred sibling so wide shallow trees are not capped by total call count.
    let mut cur_depth: u64 = 0;
    let mut last_prog: u64 = if bounded {
        outer_bound_progress(ast, conts, at, sink)
    } else {
        0
    };
    let failed: Option<Fault> = match 'try_19: {
        loop {
            if sink_reached(sink, stop) {
                break;
            }
            if !have_cur {
                let mut got = false;
                while !work.is_empty() {
                    match work.pop().expect("pop of an empty buffer") {
                        StageWork::Close(frame) => pop_frame(ast, frame, base_cur),
                        StageWork::Eval {
                            id,
                            env,
                            depth,
                            prog,
                            input,
                        } => {
                            cur_id = id;
                            cur_env = env;
                            cur_depth = depth;
                            last_prog = prog;
                            cur_in = input;
                            got = true;
                            break;
                        }
                    }
                }
                if !got {
                    break;
                }
                have_cur = true;
            }
            ast.cur = cur_env;
            if matches!(ast.flow[cur_id.raw as usize], Flow::Product) {
                let step_in = std::mem::replace(&mut cur_in, Value::Null);
                have_cur = false;
                let mut step_in_scope = Scoped::new(step_in, drop_value_iter);
                let step_in = &mut *step_in_scope;
                match product_stage(ast, cur_id, step_in, conts, at, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                continue;
            }
            match ast.nodes[cur_id.raw as usize] {
                Node::Identity => {
                    let step_in = std::mem::replace(&mut cur_in, Value::Null);
                    have_cur = false;
                    if at >= conts.len() as u64 {
                        match sink_push(sink, step_in) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                    } else {
                        match eval_pipe_owned_limited(ast, conts, at, step_in, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                    }
                }
                Node::Comma { left, right }
                    if (is_cheap_value(&cur_in)
                        || matches!(ast.nodes[left.raw as usize], Node::Identity)
                        || !reads_dot_at(ast, left)
                        || !reads_dot_at(ast, right)) =>
                {
                    if matches!(ast.nodes[left.raw as usize], Node::Identity) {
                        match eval_pipe_limited(ast, conts, at, &cur_in, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                        cur_id = right;
                    } else {
                        if work.len() as u64 >= MAX_HEAP_CALL_DEPTH {
                            break 'try_19 Err(runtime("recursion limit exceeded"));
                        }
                        let rhs_in: Value = if !reads_dot_at(ast, right) {
                            Value::Null
                        } else if !reads_dot_at(ast, left) {
                            std::mem::replace(&mut cur_in, Value::Null)
                        } else {
                            clone_value(&cur_in)
                        };
                        work.push_grown(StageWork::Eval {
                            id: right,
                            env: cur_env,
                            depth: cur_depth,
                            prog: last_prog,
                            input: rhs_in,
                        });
                        cur_id = left;
                    }
                }
                Node::If { cond, then, els } => {
                    let Some(cv) = (match eval_single_scratch(ast, cond, &cur_in, &mut scratch) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) else {
                        drop_value_iter(std::mem::replace(&mut cur_in, Value::Null));
                        have_cur = false;
                        continue;
                    };
                    let ok = truthy(&cv);
                    drop_value_iter(cv);
                    cur_id = if ok { then } else { els };
                }
                Node::Pipe { left, right }
                    if !ast.effects
                        && !multiple(&ast.flow, left)
                        && !(!ast.bind_memo.is_empty()
                            && matches!(ast.nodes[left.raw as usize], Node::EnvVar { .. })) =>
                {
                    if pipe_splits_fused_pair(ast, left, right, conts, at) {
                        // Flatten and run any all-single prefix iteratively so a trailing
                        // recursive call in `right` (e.g. `[., -1] | (add | f)`) stays on the
                        // heap trampoline instead of re-entering `eval_call_stage_iter`.
                        let steps = flatten_pipe(ast, cur_id);
                        if steps.len() == 1 {
                            cur_id = steps[0];
                            continue;
                        }
                        let prefix_single = 'find_22: {
                            for i in 1..steps.len() as u64 {
                                if multiple(&ast.flow, steps[i as usize]) {
                                    break 'find_22 false;
                                }
                            }
                            true
                        };
                        let prefix_plain = prefix_single
                            && ('find_24: {
                                for i in 1..steps.len() as u64 {
                                    if !can_eval_one_stage(ast, steps[i as usize]) {
                                        break 'find_24 false;
                                    }
                                }
                                true
                            });
                        let tail_single = prefix_single && !multiple(&ast.flow, steps[0]);
                        let var_root: Option<u64> =
                            if tail_single && is_var_chain_rhs(ast, steps[0]) {
                                steps_end_var_chain(ast, &steps)
                            } else {
                                None
                            };
                        let fuse_tail = matches!(var_root, Some(_))
                            || (tail_single && is_fused_pipe_pair(ast, steps[1], steps[0]));
                        let memo_tail = prefix_single
                            && !fuse_tail
                            && !ast.bind_memo.is_empty()
                            && matches!(ast.nodes[steps[1].raw as usize], Node::EnvVar { .. })
                            && matches!(&ast.nodes[steps[0].raw as usize], Node::Call { op, arg: None } if pure_memo_bit(*op) != 0);
                        let step_in = std::mem::replace(&mut cur_in, Value::Null);
                        if !prefix_single || memo_tail || (fuse_tail && !prefix_plain) {
                            have_cur = false;
                            match eval_stage_limited_at(
                                ast, cur_id, conts, at, 0, &step_in, stop, sink,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_19 Err(e),
                            };
                            continue;
                        }
                        if fuse_tail {
                            have_cur = false;
                            if let Some(vi) = var_root
                                && vi < MAX_BORROW_PIPE_DEPTH
                                && matches!(
                                    ast.nodes[steps[0].raw as usize],
                                    Node::Field { .. } | Node::Index { .. }
                                )
                                && cont_continues_var_chain(ast, conts, at)
                            {
                                if vi + 1 < steps.len() as u64 {
                                    let pre = &steps[(vi + 1) as usize..steps.len()];
                                    match eval_pipe_steps_owned_into(
                                        ast,
                                        pre,
                                        step_in,
                                        &mut scratch,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_19 Err(e),
                                    };
                                    if scratch.is_empty() {
                                        continue;
                                    }
                                    let _ = scratch.pop().expect("pop of an empty buffer");
                                } else {
                                    let _ = step_in;
                                }
                                let proj = &steps[..vi as usize];
                                let (next_at, got) = match eval_var_pipe_conts(
                                    ast,
                                    steps[vi as usize],
                                    proj,
                                    conts,
                                    at,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_19 Err(e),
                                };
                                if let Some(nv) = got {
                                    if next_at >= conts.len() as u64 {
                                        match sink_push(sink, nv) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_19 Err(e),
                                        };
                                    } else {
                                        match eval_pipe_owned_limited(
                                            ast, conts, next_at, nv, stop, sink,
                                        ) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_19 Err(e),
                                        };
                                    }
                                }
                                continue;
                            }
                            match eval_pipe_steps_owned_into(ast, &steps, step_in, &mut scratch) {
                                Ok(v) => v,
                                Err(e) => break 'try_19 Err(e),
                            };
                            if !scratch.is_empty() {
                                let nv = scratch.pop().expect("pop of an empty buffer");
                                if at >= conts.len() as u64 {
                                    match sink_push(sink, nv) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_19 Err(e),
                                    };
                                } else {
                                    match eval_pipe_owned_limited(ast, conts, at, nv, stop, sink) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_19 Err(e),
                                    };
                                }
                            }
                            continue;
                        }
                        if prefix_plain {
                            let prefix = &steps[1..steps.len()];
                            match eval_pipe_steps_owned_into(ast, prefix, step_in, &mut scratch) {
                                Ok(v) => v,
                                Err(e) => break 'try_19 Err(e),
                            };
                        } else {
                            // Keep `Flow.Single` user calls/binds on the stage evaluator so
                            // `eval_owned_into` cannot bypass `eval_call_stage_iter`.
                            let mut fwd: Vec<NodeId> = Vec::with_capacity(steps.len() - 1);
                            let mut i = steps.len() as u64;
                            while i > 1 {
                                i -= 1;
                                fwd.push_grown(steps[i as usize]);
                            }
                            let inner = conts_of(ast, &fwd);
                            let mut pre_sink =
                                sink_buf(std::mem::replace(&mut scratch, Vec::new()));
                            match eval_stage_limited(
                                ast,
                                fwd[0],
                                &inner,
                                1,
                                &step_in,
                                None,
                                &mut pre_sink,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_19 Err(e),
                            };
                            scratch = std::mem::replace(&mut pre_sink.items, Vec::new());
                        }
                        if scratch.is_empty() {
                            have_cur = false;
                            continue;
                        }
                        cur_in = scratch.pop().expect("pop of an empty buffer");
                        cur_id = steps[0];
                        continue;
                    }
                    if matches!(ast.nodes[left.raw as usize], Node::Identity) {
                        cur_id = right;
                        continue;
                    }
                    let got = if !is_cheap_value(&cur_in) {
                        let owned_in = std::mem::replace(&mut cur_in, Value::Null);
                        match eval_pipe_lhs_owned(ast, left, owned_in, &mut scratch) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        }
                    } else {
                        let r = match eval_single_scratch(ast, left, &cur_in, &mut scratch) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                        drop_value_iter(std::mem::replace(&mut cur_in, Value::Null));
                        r
                    };
                    let Some(nv) = got else {
                        have_cur = false;
                        continue;
                    };
                    cur_in = nv;
                    cur_id = right;
                }
                Node::Bind {
                    expr,
                    pattern: Pattern::Var(slot),
                    body,
                } if !multiple(&ast.flow, expr)
                    && !matches!(ast.nodes[expr.raw as usize], Node::Identity) =>
                {
                    let Some(bv) = (match eval_single_scratch(ast, expr, &cur_in, &mut scratch) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) else {
                        drop_value_iter(std::mem::replace(&mut cur_in, Value::Null));
                        have_cur = false;
                        continue;
                    };
                    if work.len() as u64 >= MAX_HEAP_CALL_DEPTH {
                        drop_value_iter(bv);
                        break 'try_19 Err(runtime("recursion limit exceeded"));
                    }
                    let frame =
                        push_frame(ast, cur_env, single_var_frame_owned(slot, bv), Vec::new());
                    work.push_grown(StageWork::Close(frame));
                    cur_env = frame;
                    cur_id = body;
                }
                Node::CallUser { func, holder, .. }
                    if all_val_args_single(ast, func, cur_id)
                        && (is_cheap_value(&cur_in) || !reads_dot_at(ast, cur_id)) =>
                {
                    if !is_cheap_value(&cur_in) {
                        drop_value_iter(std::mem::replace(&mut cur_in, Value::Null));
                    }
                    if bounded {
                        let prog = outer_bound_progress(ast, conts, at, sink);
                        if prog != last_prog {
                            cur_depth = 0;
                            last_prog = prog;
                        }
                    }
                    if cur_depth >= MAX_LOOP_STEPS {
                        break 'try_19 Err(runtime("recursion limit exceeded"));
                    }
                    cur_depth += 1;
                    let need_funcs = ast.funcs[func as usize].has_call_param;
                    if ast.frames.len() as u64 - base_frames >= MAX_HEAP_CALL_DEPTH
                        || work.len() as u64 >= MAX_HEAP_CALL_DEPTH
                    {
                        break 'try_19 Err(runtime("recursion limit exceeded"));
                    }
                    let frame = open_call_heap(ast, holder, cur_id, need_funcs);
                    let Some(body) = (match fill_scalar_call_args(
                        ast,
                        func,
                        frame,
                        cur_id,
                        &cur_in,
                        &mut scratch,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    }) else {
                        pop_frame(ast, frame, cur_env);
                        drop_value_iter(std::mem::replace(&mut cur_in, Value::Null));
                        have_cur = false;
                        continue;
                    };
                    let can_tco = !need_funcs
                        && !work.is_empty()
                        && (match &work[work.len() - 1] {
                            StageWork::Close(prev_f) => {
                                *prev_f + 1 == frame
                                    && ast.frames[frame as usize].parent < *prev_f
                                    && !has_bind_memo_from(ast, *prev_f)
                            }
                            StageWork::Eval { .. } => false,
                        });
                    if can_tco {
                        let dst = frame - 1;
                        replace_tail_frame(ast, dst);
                        cur_env = dst;
                    } else {
                        work.push_grown(StageWork::Close(frame));
                        cur_env = frame;
                    }
                    cur_id = body;
                }
                _ => {
                    let step_in = std::mem::replace(&mut cur_in, Value::Null);
                    have_cur = false;
                    let mut step_in_scope = Scoped::new(step_in, drop_value_iter);
                    let step_in = &mut *step_in_scope;
                    match eval_stage_limited_at(ast, cur_id, conts, at, 0, step_in, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_19 Err(e),
                    };
                }
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    if have_cur {
        drop_value_iter(cur_in);
    }
    drain_buf_iter(&mut scratch);
    drain_stage_work(&mut work);
    pop_frame(ast, base_frames, base_cur);
    ast.depth = base_depth;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}
