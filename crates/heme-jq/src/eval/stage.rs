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
            _ => {}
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
        Node::Comma { .. } => {
            let parts = comma_parts(ast, id);
            let mut i = parts.len() as u64;
            while i > 0 && !sink_reached(sink, stop) {
                i -= 1;
                eval_stage_limited(ast, parts[i as usize], conts, at, v, stop, sink)?;
            }
            Ok(())
        }
        Node::Assign { path, op, rhs } => {
            if matches!(*op, AssignOp::Update) {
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
            if matches!(ast.nodes[expr.raw as usize], Node::Identity)
                && let Pattern::Var(slot) = pattern
            {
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
            let body_conts_own__;
            let body_conts: &Vec<Cont> = if has_tail {
                body_conts_own__ = conts_prefix(
                    Cont {
                        id: *body,
                        env: ast.cur,
                        kind: ContKind::TryExit(tok),
                    },
                    conts,
                    at,
                );
                &body_conts_own__
            } else {
                conts
            };
            let body_at: u64 = if has_tail { 0 } else { at };
            let caught: Option<Str> = match 'try_6: {
                match eval_stage_limited(ast, *body, body_conts, body_at, v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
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
            if let Some(err_msg) = &caught {
                let payload: Option<Value> = take_error_value(ast);
                if let Some(h) = *handler {
                    let arg: Value = match payload {
                        Some(got) => got,
                        None => Value::Str(rt::owned(&err_msg)),
                    };
                    eval_stage_limited(ast, h, conts, at, &arg, stop, sink)?;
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
            let failed: Option<Fault> = match 'try_7: {
                match eval_stage_limited(ast, *left, &alt_conts, 0, v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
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
            let caller = ast.cur;
            let frame = open_call(ast, *holder, args)?;
            let end_8__ = { call_arguments(ast, *func, frame, 0, v, conts, at, stop, sink) };
            close_call(ast, frame, caller);
            end_8__
        }
        Node::CallParam { holder, slot, .. } => {
            eval_call_param_limited(ast, *holder, *slot, conts, at, v, stop, sink)
        }
        Node::Iterate(optional) => {
            iterate_limited(ast, v, *optional, conts, at, borrow_depth, stop, sink)
        }
        Node::Foreach { .. } => foreach_stream_limited(ast, id, conts, at, v, stop, sink),
        Node::Reduce { .. } => reduce_stream_limited(ast, id, conts, at, v, stop, sink),
        Node::If { cond, then, els } => {
            let mut conds: Vec<Value> = Vec::new();
            eval_into(ast, *cond, v, &mut conds)?;
            for i in 0..conds.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                let branch: NodeId = if truthy(&conds[i as usize]) {
                    *then
                } else {
                    *els
                };
                eval_stage_limited(ast, branch, conts, at, v, stop, sink)?;
            }
            Ok(())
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
