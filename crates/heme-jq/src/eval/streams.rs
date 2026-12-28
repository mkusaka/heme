//! `apps/bjq/eval/streams.blood`.
use crate::*;

/// Streams `JOIN($idx; stream; idx_expr)` (and the four-argument form): jq's own definition is
/// `stream | [., $idx[idx_expr]]`, so every row's pair is written before the next row runs and a
/// fault keeps the rows already written. The index filter is evaluated once, before the stream.
pub(crate) fn join_stream_limited(
    ast: &mut Ast,
    a: NodeId,
    b: NodeId,
    c: NodeId,
    d: Option<NodeId>,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut indexes: Vec<Value> = Vec::new();
    let end_1__ = {
        let mut held = eval_held(ast, a, input, &mut indexes);
        let end_2__ = 'defer_2: {
            for i in 0..indexes.len() as u64 {
                if sink_reached(sink, stop) {
                    break 'defer_2 Ok(());
                }
                let slot: u64 = ast.binds.len() as u64;
                ast.binds.push_grown(clone_value(&indexes[i as usize]));
                let inner: Vec<Cont> = conts_prefix(
                    Cont {
                        id: NodeId { raw: 0 },
                        env: ast.cur,
                        kind: ContKind::JoinRow {
                            slot,
                            idx_expr: c,
                            join_expr: d,
                        },
                    },
                    conts,
                    at,
                );
                let failed: Option<Fault> = match 'try_4: {
                    match eval_stage_limited(ast, b, &inner, 0, input, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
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
                truncate_vec_values_iter(&mut ast.binds, slot);
                if let Some(err) = &failed {
                    break 'defer_2 Err(err.clone());
                }
            }
            if !sink_reached(sink, stop) {
                match raise_held(ast, &mut held) {
                    Ok(v) => v,
                    Err(e) => break 'defer_2 Err(e),
                };
            };
            Ok(())
        };
        drop_held_fault(&mut held);
        end_2__
    };
    drain_buf_iter(&mut indexes);
    end_1__
}

/// One row of a streamed `JOIN`: build `[row, index[idx_expr]]` and run the join expression (or
/// forward the pair) into the rest of the pipe.
pub(crate) fn run_join_row(
    ast: &mut Ast,
    slot: u64,
    idx_expr: NodeId,
    join_expr: Option<NodeId>,
    conts: &Vec<Cont>,
    at: u64,
    row: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut keys: Vec<Value> = Vec::new();
    if let Err(err) = eval_into(ast, idx_expr, &row, &mut keys) {
        drop_value_iter(row);
        return Err(err.clone());
    }
    let mut pair: Vec<Value> = Vec::new();
    buf_reserve(&mut pair, 1 + keys.len() as u64);
    pair.push_grown(row);
    for k in 0..keys.len() as u64 {
        dyn_index_into(
            &ast.binds[slot as usize],
            &keys[k as usize],
            false,
            &mut pair,
        )?;
    }
    let joined: Value = guard_container_depth(ast, list_of(pair), 1)?;
    match join_expr {
        Some(j) => {
            if let Err(err) = eval_stage_limited(ast, j, conts, at, &joined, stop, sink) {
                drop_value_iter(joined);
                return Err(err);
            }
            drop_value_iter(joined);
            Ok(())
        }
        None => {
            if !sink_reached(sink, stop) {
                eval_pipe_owned_limited(ast, conts, at, joined, stop, sink)
            } else {
                drop_value_iter(joined);
                Ok(())
            }
        }
    }
}

/// `EXPR as PATTERN | BODY` under a limit: the expression streams, and every value it makes
/// reaches the `Bind` slot this puts in front of `conts[at..]`, so `repeat(1) as $x | $x` stops
/// at the first bound value instead of running the generator to completion.
pub(crate) fn bind_stream_limited(
    ast: &mut Ast,
    id: NodeId,
    expr: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let Node::Bind { body, .. } = ast.nodes[id.raw as usize] else {
        return Err(runtime("internal: a bind stage is not a binding"));
    };
    let need_input: bool = reads_dot_at(ast, body) || conts_read_dot(ast, conts, at);
    let slot: u64 = ast.binds.len() as u64;
    if need_input {
        ast.binds.push_grown(clone_value(v));
    } else {
        ast.binds.push_grown(Value::Null);
    }
    let inner: Vec<Cont> = conts_prefix(
        Cont {
            id,
            env: ast.cur,
            kind: ContKind::Bind(slot),
        },
        conts,
        at,
    );
    let failed: Option<Fault> = match 'try_6: {
        match eval_stage_limited(ast, expr, &inner, 0, v, stop, sink) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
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
    truncate_vec_values_iter(&mut ast.binds, slot);
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// One value of a streamed `as` expression: bind it in a frame whose parent is the frame the
/// binding was written in, then run the body with the binding's own input and this stage's tail.
pub(crate) fn run_bind_limited(
    ast: &mut Ast,
    cont: Cont,
    bind: u64,
    conts: &Vec<Cont>,
    at: u64,
    item: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    let Node::Bind { pattern, body, .. } = (unsafe { rt::held(&ast.nodes[cont.id.raw as usize]) })
    else {
        return Err(runtime("internal: a bind continuation is not a binding"));
    };
    let need_input: bool = reads_dot_at(ast, *body) || conts_read_dot(ast, conts, at);
    // Check the bound input out of `ast.binds[bind]` (leaving `Null` so `ast.binds.len()` stays
    // unchanged for nested bindings) instead of deep-cloning it on every streamed item. `conts` is
    // strictly outer to this `Bind` continuation, so `body` cannot re-enter this same slot.
    let input: Value = if need_input {
        std::mem::replace(&mut ast.binds[bind as usize], Value::Null)
    } else {
        Value::Null
    };
    let failed: Option<Fault> = match 'try_7: {
        match run_bind_body_limited(
            ast, cont, pattern, *body, conts, at, &input, item, stop, sink,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_7 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    if need_input {
        ast.binds[bind as usize] = input;
    }
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn run_bind_body_limited(
    ast: &mut Ast,
    cont: Cont,
    pattern: &Pattern,
    body: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    input: &Value,
    item: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if let Pattern::Var(slot) = pattern {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        let prev = ast.cur;
        let frame = push_frame(ast, cont.env, single_var_frame(*slot, item), Vec::new());
        let end_8__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_8: {
            match eval_stage_limited(ast, body, conts, at, input, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_8 rt::Flow::Return(Err(e)),
            };
            break 'defer_8 rt::Flow::Return(Ok(()));
        };
        pop_frame(ast, frame, prev);
        match end_8__ {
            rt::Flow::Return(v) => return v,
        }
    }
    run_pattern_arms(
        ast,
        cont.id,
        cont.env,
        PatBody::Bind(body),
        conts,
        at,
        input,
        item,
        stop,
        sink,
    )
}

pub(crate) fn run_foreach_pass(
    ast: &mut Ast,
    id: NodeId,
    env: u64,
    expr: NodeId,
    initial: Value,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        drop_value_iter(initial);
        return Ok(());
    }
    let fold = begin_fold(ast, initial)?;
    let inner: Vec<Cont> = conts_prefix(
        Cont {
            id,
            env,
            kind: ContKind::Foreach(fold),
        },
        conts,
        at,
    );
    let failed: Option<Fault> = match 'try_9: {
        match eval_stage_limited(ast, expr, &inner, 0, input, stop, sink) {
            Ok(v) => v,
            Err(e) => break 'try_9 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    let tail_err: Option<Fault> = if matches!(failed, None) {
        match 'try_10: {
            if ast.folds[fold as usize].acc_ub >= MAX_TREE_DEPTH {
                let end_v = match check_owned_depth(
                    Fold::take_value(&mut ast.folds[fold as usize]),
                    MAX_TREE_DEPTH,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                drop_value_iter(end_v);
            } else {
                Fold::drain_iter(&mut ast.folds[fold as usize]);
            }
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    } else {
        Fold::drain_iter(&mut ast.folds[fold as usize]);
        None
    };
    ast.folds.truncate(fold as usize);
    if let Some(err) = &failed {
        return Err(err.clone());
    }
    if let Some(err) = &tail_err {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn run_foreach_init_limited(
    ast: &mut Ast,
    cont: Cont,
    slot: u64,
    conts: &Vec<Cont>,
    at: u64,
    initial: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let Node::Foreach { expr, .. } = ast.nodes[cont.id.raw as usize] else {
        drop_value_iter(initial);
        return Err(runtime("internal: a foreach continuation is not a foreach"));
    };
    let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
    let failed: Option<Fault> = match 'try_11: {
        match run_foreach_pass(
            ast, cont.id, cont.env, expr, initial, &input, conts, at, stop, sink,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_11 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    ast.binds[slot as usize] = input;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// `foreach EXPR as PATTERN (INIT; UPDATE; EXTRACT)` streamed: each init value starts one pass,
/// the source runs through a `Foreach` continuation, and every extracted value goes on to this
/// stage's tail. A fault keeps every value the earlier items already made.
pub(crate) fn foreach_stream_limited(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let Node::Foreach { expr, init, .. } = ast.nodes[id.raw as usize] else {
        return Err(runtime("internal: a foreach stage is not a foreach"));
    };
    if multiple(&ast.flow, init) {
        let slot: u64 = ast.binds.len() as u64;
        ast.binds.push_grown(clone_value(v));
        let end_12__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_12: {
            let inner = conts_prefix(
                Cont {
                    id,
                    env: ast.cur,
                    kind: ContKind::ForeachInit(slot),
                },
                conts,
                at,
            );
            match eval_stage_limited(ast, init, &inner, 0, v, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_12 rt::Flow::Return(Err(e)),
            };
            break 'defer_12 rt::Flow::Return(Ok(()));
        };
        truncate_vec_values_iter(&mut ast.binds, slot);
        match end_12__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut inits: Vec<Value> = Vec::new();
    let end_13__ = {
        let mut held = eval_held(ast, init, v, &mut inits);
        let end_14__ = 'defer_14: {
            for si in 0..inits.len() as u64 {
                if sink_reached(sink, stop) {
                    break 'defer_14 Ok(());
                }
                match {
                    let env = ast.cur;
                    run_foreach_pass(
                        ast,
                        id,
                        env,
                        expr,
                        clone_value(&inits[si as usize]),
                        v,
                        conts,
                        at,
                        stop,
                        sink,
                    )
                } {
                    Ok(v) => v,
                    Err(e) => break 'defer_14 Err(e),
                };
            }
            if !sink_reached(sink, stop) {
                match raise_held(ast, &mut held) {
                    Ok(v) => v,
                    Err(e) => break 'defer_14 Err(e),
                };
            };
            Ok(())
        };
        drop_held_fault(&mut held);
        end_14__
    };
    drain_buf_iter(&mut inits);
    end_13__
}

/// Streams `reduce EXPR as PATTERN (INIT; UPDATE)` across multi-valued initializers so a cutoff
/// stops before later initializers or `input` calls run.
pub(crate) fn reduce_stream_limited(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let Node::Reduce { init, .. } = ast.nodes[id.raw as usize] else {
        return Err(runtime("internal: a reduce stage is not a reduce"));
    };
    if !multiple(&ast.flow, init) {
        forward_whole(ast, id, conts, at, v, stop, sink)?;
        return Ok(());
    }
    let slot: u64 = ast.binds.len() as u64;
    ast.binds.push_grown(clone_value(v));
    let end_16__ = {
        let inner = conts_prefix(
            Cont {
                id,
                env: ast.cur,
                kind: ContKind::ReduceInit(slot),
            },
            conts,
            at,
        );
        eval_stage_limited(ast, init, &inner, 0, v, stop, sink)
    };
    truncate_vec_values_iter(&mut ast.binds, slot);
    end_16__
}

pub(crate) fn run_reduce_init_limited(
    ast: &mut Ast,
    cont: Cont,
    slot: u64,
    conts: &Vec<Cont>,
    at: u64,
    initial: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let Node::Reduce { expr, .. } = ast.nodes[cont.id.raw as usize] else {
        drop_value_iter(initial);
        return Err(runtime("internal: a reduce continuation is not a reduce"));
    };
    let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
    let res: Result<Value, Fault> = match 'try_17: {
        Ok(Ok(
            match eval_reduce_one(ast, cont.id, cont.env, expr, initial, &input) {
                Ok(v) => v,
                Err(e) => break 'try_17 Err(e),
            },
        ))
    } {
        Ok(v) => v,
        Err(err) => Err(err.clone()),
    };
    ast.binds[slot as usize] = input;
    let out = match res {
        Ok(v) => v,
        Err(err) => return Err(err),
    };
    eval_pipe_owned_limited(ast, conts, at, out, stop, sink)
}

/// One source value of a streamed `foreach`: bind the pattern, move the carried `Value` into the
/// update (`Value.Object(JsonObj)` carries its own `buf<u32>` hash index and moves in O(1)),
/// forward every extracted value through the single real `eval_stage_limited` evaluator, then
/// store the update's last value back for the next item.
pub(crate) fn run_foreach_limited(
    ast: &mut Ast,
    cont: Cont,
    fold: u64,
    conts: &Vec<Cont>,
    at: u64,
    item: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[cont.id.raw as usize]) } {
        Node::Foreach {
            pattern,
            update,
            extract,
            ..
        } => {
            if let Pattern::Var(slot) = pattern {
                let prev = ast.cur;
                let frame = push_frame(
                    ast,
                    cont.env,
                    single_var_frame_owned(*slot, item),
                    Vec::new(),
                );
                let end_18__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_18: {
                    match run_fold_value(ast, fold, *update, *extract, conts, at, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'defer_18 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_18 rt::Flow::Return(Ok(()));
                };
                pop_frame(ast, frame, prev);
                match end_18__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            let mut holder = vec![item];
            let end_19__ = {
                run_pattern_arms(
                    ast,
                    cont.id,
                    cont.env,
                    PatBody::Foreach {
                        fold,
                        update: *update,
                        extract: *extract,
                    },
                    conts,
                    at,
                    &Value::Null,
                    &holder[0],
                    stop,
                    sink,
                )
            };
            drain_buf_iter(&mut holder);
            end_19__
        }
        _ => Err(runtime("internal: a foreach continuation is not a foreach")),
    }
}

/// Measures `updates` when a step reached `MAX_TREE_DEPTH` so `ast.max_depth_ub` stays a tight
/// sound bound over both `updates` and every live external value (`ext_ub`).
pub(crate) fn measure_fold_updates_ub(
    ast: &mut Ast,
    ext_ub: u64,
    updates: &mut Vec<Value>,
) -> Result<u64, Fault> {
    if ast.max_depth_ub < MAX_TREE_DEPTH {
        return Ok(ast.max_depth_ub);
    }
    let mut updates_ub: u64 = FAST_WALK_DEPTH;
    let mut i: u64 = 0;
    while i < updates.len() as u64 {
        let v = take_slot(updates, i);
        let (cv, d) = match check_owned_depth_measured(v, MAX_TREE_DEPTH) {
            Ok(v) => v,
            Err(err) => {
                drain_buf_iter(updates);
                return Err(err);
            }
        };
        if d > updates_ub {
            updates_ub = d;
        }
        put_slot(updates, i, cv);
        i += 1;
    }
    ast.max_depth_ub = if ext_ub > updates_ub {
        ext_ub
    } else {
        updates_ub
    };
    Ok(updates_ub)
}

/// One item of a fold: snapshot `ext_ub` over all live values outside `ast.folds`, restore the
/// parked accumulator's `acc_ub`, run `update` on the owned state, and return `(updates, ext_ub, updates_ub, held)`.
pub(crate) fn fold_updates(
    ast: &mut Ast,
    fold: u64,
    update: NodeId,
) -> Result<(Vec<Value>, u64, u64, Option<HeldFault>), Fault> {
    let ext_ub: u64 = ast.max_depth_ub;
    let acc_ub: u64 = ast.folds[fold as usize].acc_ub;
    if acc_ub > ast.max_depth_ub {
        ast.max_depth_ub = acc_ub;
    }
    let value: Value = Fold::take_value(&mut ast.folds[fold as usize]);
    let mut updates: Vec<Value> = Fold::take_scratch(&mut ast.folds[fold as usize]);
    let mut held = eval_owned_held(ast, update, value, &mut updates);
    let end_21__ = 'defer_21: {
        let updates_ub: u64 = match measure_fold_updates_ub(ast, ext_ub, &mut updates) {
            Ok(v) => v,
            Err(err) => {
                ast.folds[fold as usize].acc_ub = FAST_WALK_DEPTH;
                Fold::put_value(&mut ast.folds[fold as usize], Value::Null);
                break 'defer_21 Err(err);
            }
        };
        Ok((
            updates,
            ext_ub,
            updates_ub,
            std::mem::replace(&mut held, None),
        ))
    };
    drop_held_fault(&mut held);
    end_21__
}

pub(crate) fn fold_next_ext_ub(
    ast: &Ast,
    ext_ub: u64,
    at: u64,
    conts: &Vec<Cont>,
    sink: &EvalSink,
    sink_before: u64,
) -> u64 {
    let post_ub: u64 = ast.max_depth_ub;
    if at < conts.len() as u64 {
        post_ub
    } else if matches!(sink.mode, SinkMode::Collect) && post_ub > ext_ub {
        let saw_deep = 'find_22: {
            for k in sink_before..sink.items.len() as u64 {
                if has_depth_at_least(&sink.items[k as usize], FAST_WALK_DEPTH) {
                    break 'find_22 true;
                }
            }
            false
        };
        if saw_deep { post_ub } else { ext_ub }
    } else {
        ext_ub
    }
}

pub(crate) fn run_foreach_extract(
    ast: &mut Ast,
    fold: u64,
    extract: Option<NodeId>,
    conts: &Vec<Cont>,
    at: u64,
    mut item: Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if sink_reached(sink, stop) {
        drop_value_iter(item);
        return Ok(());
    }
    let u_ub: u64 = if ast.max_depth_ub >= MAX_TREE_DEPTH {
        let (cv, d) = check_owned_depth_measured(item, MAX_TREE_DEPTH)?;
        item = cv;
        d
    } else {
        ast.max_depth_ub
    };
    let mut holder = vec![item];
    let end_24__ = {
        ast.folds[fold as usize].acc_ub = u_ub;
        Fold::set_value(&mut ast.folds[fold as usize], clone_value(&holder[0]));
        match extract {
            Some(node) => eval_stage_limited(ast, node, conts, at, &holder[0], stop, sink),
            None => eval_pipe_owned_limited(
                ast,
                conts,
                at,
                holder.pop().expect("pop of an empty buffer"),
                stop,
                sink,
            ),
        }
    };
    drain_buf_iter(&mut holder);
    end_24__
}

pub(crate) fn run_fold_value(
    ast: &mut Ast,
    fold: u64,
    update: NodeId,
    extract: Option<NodeId>,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let sink_before: u64 = if matches!(sink.mode, SinkMode::Collect) {
        sink.items.len() as u64
    } else {
        0
    };
    if multiple(&ast.flow, update) {
        let ext_ub: u64 = ast.max_depth_ub;
        let acc_ub: u64 = ast.folds[fold as usize].acc_ub;
        if acc_ub > ast.max_depth_ub {
            ast.max_depth_ub = acc_ub;
        }
        let mut old_holder = vec![Fold::take_value(&mut ast.folds[fold as usize])];
        let end_25__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_25: {
            ast.folds[fold as usize].acc_ub = FAST_WALK_DEPTH;
            Fold::put_value(&mut ast.folds[fold as usize], Value::Null);
            let inner = conts_prefix(
                Cont {
                    id: update,
                    env: ast.cur,
                    kind: ContKind::ForeachExtract { fold, extract },
                },
                conts,
                at,
            );
            match eval_stage_limited(ast, update, &inner, 0, &old_holder[0], stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_25 rt::Flow::Return(Err(e)),
            };
            ast.max_depth_ub = fold_next_ext_ub(ast, ext_ub, at, conts, sink, sink_before);
            break 'defer_25 rt::Flow::Return(Ok(()));
        };
        drain_buf_iter(&mut old_holder);
        match end_25__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let (mut updates, ext_ub, updates_ub, mut held) = fold_updates(ast, fold, update)?;
    let end_26__ = 'defer_26: {
        let mut extract_err: Option<Fault> = None;
        let mut last_u: Option<u64> = None;
        for u in 0..updates.len() as u64 {
            if sink_reached(sink, stop) {
                break;
            }
            last_u = Some(u);
            if let Err(err) = 'try_28: {
                match extract {
                    Some(node) => {
                        if !ast.effects
                            && !multiple(&ast.flow, node)
                            && at >= conts.len() as u64
                            && matches!(stop, None)
                            && matches!(sink.mode, SinkMode::Collect)
                        {
                            match eval_into(ast, node, &updates[u as usize], &mut sink.items) {
                                Ok(v) => v,
                                Err(e) => break 'try_28 Err(e),
                            };
                        } else {
                            match eval_stage_limited(
                                ast,
                                node,
                                conts,
                                at,
                                &updates[u as usize],
                                stop,
                                sink,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_28 Err(e),
                            };
                        }
                    }
                    None => {
                        match eval_pipe_limited(ast, conts, at, &updates[u as usize], stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'try_28 Err(e),
                        }
                    }
                }
                Ok(())
            } {
                extract_err = Some(err);
                break;
            }
        }
        let next_ext_ub: u64 = fold_next_ext_ub(ast, ext_ub, at, conts, sink, sink_before);
        // The carried state is the update's last value (or the value whose extract faulted, so `?//`
        // retries see the updated accumulator), null when the update made none.
        let next: Value = if matches!(extract_err, Some(_)) {
            match last_u {
                Some(idx) => {
                    while updates.len() as u64 > idx + 1 {
                        drop_value_iter(updates.pop().expect("pop of an empty buffer"));
                    }
                    updates.pop().expect("pop of an empty buffer")
                }
                None => Value::Null,
            }
        } else if !updates.is_empty() {
            updates.pop().expect("pop of an empty buffer")
        } else {
            Value::Null
        };
        while !updates.is_empty() {
            drop_value_iter(updates.pop().expect("pop of an empty buffer"));
        }
        ast.folds[fold as usize].acc_ub = updates_ub;
        Fold::put_scratch(&mut ast.folds[fold as usize], updates);
        Fold::put_value(&mut ast.folds[fold as usize], next);
        if let Some(err) = &extract_err {
            break 'defer_26 Err(err.clone());
        }
        if matches!(held, Some(_)) && !sink_reached(sink, stop) {
            match raise_held(ast, &mut held) {
                Ok(v) => v,
                Err(e) => break 'defer_26 Err(e),
            };
        }
        ast.max_depth_ub = next_ext_ub;
        Ok(())
    };
    drop_held_fault(&mut held);
    end_26__
}

/// Runs one continuation slot in its own lexical frame, restoring the caller's frame on every
/// path — a callee's frame must never leak into the tail that runs after it.
pub(crate) fn run_cont_limited(
    ast: &mut Ast,
    cont: Cont,
    prev: u64,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let failed: Option<Fault> = match 'try_31: {
        match eval_stage_limited(ast, cont.id, conts, at, v, stop, sink) {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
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
    ast.cur = prev;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}

/// The universal rule for a node that is not a generator: evaluate it once with the plain
/// evaluator (no stopping rule, so every buffer it fills is complete) and forward what it made,
/// one value at a time, until the sink is full. A fault goes on after the values made before it,
/// unless one of them filled the sink.
pub(crate) fn forward_whole(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if at >= conts.len() as u64 && matches!(stop, None) && matches!(sink.mode, SinkMode::Collect) {
        eval_into(ast, id, v, &mut sink.items)?;
        return Ok(());
    }
    if !multiple(&ast.flow, id) && !sink_reached(sink, stop) {
        if let Some(one) = eval_one(ast, id, v)? {
            if sink_reached(sink, stop) {
                drop_value_iter(one);
            } else if at >= conts.len() as u64 {
                sink_push(sink, one)?;
            } else {
                eval_pipe_owned_limited(ast, conts, at, one, stop, sink)?;
            }
        }
        return Ok(());
    }
    let mut tmp: Vec<Value> = Vec::new();
    let end_32__ = {
        // Not [[eval_held]]: that streams a generator, which is how the walk got here.
        let mut held: Option<HeldFault> = match 'try_33: {
            match eval_into(ast, id, v, &mut tmp) {
                Ok(v) => v,
                Err(e) => break 'try_33 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(hold_fault(ast, err)),
        };
        let end_34__ = 'defer_34: {
            // Drain from the end so each value leaves the buffer by move: forwarding one value at a time
            // must not clone the elements a whole-node step just built.
            reverse_buf(&mut tmp);
            while !tmp.is_empty() {
                if sink_reached(sink, stop) {
                    break 'defer_34 Ok(());
                }
                let popped: Value = tmp.pop().expect("pop of an empty buffer");
                match eval_pipe_owned_limited(ast, conts, at, popped, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_34 Err(e),
                };
            }
            if !sink_reached(sink, stop) {
                match raise_held(ast, &mut held) {
                    Ok(v) => v,
                    Err(e) => break 'defer_34 Err(e),
                };
            };
            Ok(())
        };
        drop_held_fault(&mut held);
        end_34__
    };
    drain_buf_iter(&mut tmp);
    end_32__
}

/// A nested `left | right` inside a stage: its own chain runs first and hands every value it
/// makes to this stage's continuation.
pub(crate) fn eval_pipe_node_limited(
    ast: &mut Ast,
    id: NodeId,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if !ast.effects
        && let Node::Pipe { left, right } = ast.nodes[id.raw as usize]
        && !matches!(ast.nodes[left.raw as usize], Node::Pipe { .. })
        && !matches!(ast.nodes[right.raw as usize], Node::Pipe { .. })
        && !multiple(&ast.flow, left)
        && !matches!(
            ast.nodes[left.raw as usize],
            Node::Field { .. }
                | Node::Index { .. }
                | Node::Var(_)
                | Node::EnvVar { .. }
                | Node::Call {
                    op: Builtin::Select | Builtin::Values,
                    ..
                }
        )
        && can_eval_one_stage(ast, left)
        && !is_fused_count_step(ast, left)
    {
        if matches!(ast.nodes[left.raw as usize], Node::Identity) {
            eval_stage_limited(ast, right, conts, at, v, stop, sink)?;
            return Ok(());
        }
        if let Some(mid) = eval_one(ast, left, v)? {
            if at >= conts.len() as u64
                && matches!(stop, None)
                && matches!(sink.mode, SinkMode::Collect)
                && !multiple(&ast.flow, right)
                && can_eval_one_stage(ast, right)
            {
                eval_owned_into(ast, right, mid, &mut sink.items)?;
            } else {
                let mut mid_scope = Scoped::new(mid, drop_value_iter);
                let mid = &mut *mid_scope;
                eval_stage_limited(ast, right, conts, at, mid, stop, sink)?;
            }
        }
        return Ok(());
    }
    let steps: Vec<NodeId> = flatten_forward(ast, id);
    let inner: Vec<Cont> = conts_of(ast, &steps);
    if inner.is_empty() {
        eval_pipe_limited(ast, conts, at, v, stop, sink)?;
        return Ok(());
    }
    // The first stage can borrow its input (notably .[] in a reduce). Entering
    // eval_pipe_limited first would make it clone the entire array to own the cursor.
    if at >= conts.len() as u64 {
        eval_stage_limited(ast, steps[0], &inner, 1, v, stop, sink)?;
        return Ok(());
    }
    let mut joined: Vec<Cont> =
        Vec::with_capacity((inner.len() as u64 + conts.len() as u64 - at) as usize);
    for i in 0..inner.len() as u64 {
        joined.push_grown(inner[i as usize]);
    }
    for i in at..conts.len() as u64 {
        joined.push_grown(conts[i as usize]);
    }
    eval_stage_limited(ast, steps[0], &joined, 1, v, stop, sink)
}

/// [[flatten_pipe]] in execution order (`fwd[0]` runs first), which is the order the limited
/// walker walks.
pub(crate) fn flatten_forward(ast: &Ast, id: NodeId) -> Vec<NodeId> {
    let steps: Vec<NodeId> = flatten_pipe(ast, id);
    let mut fwd: Vec<NodeId> = Vec::with_capacity(steps.len());
    let mut i: u64 = steps.len() as u64;
    while i > 0 {
        i = i - 1;
        fwd.push_grown(steps[i as usize]);
    }
    fwd
}

/// Forwards one borrowed `.[]` element into a `.Step` or `.Bind` continuation without cloning it.
pub(crate) fn emit_iter_item(
    ast: &mut Ast,
    conts: &Vec<Cont>,
    at: u64,
    borrow_depth: u64,
    item: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if at < conts.len() as u64 {
        let cont = conts[at as usize];
        match cont.kind {
            ContKind::Step if borrow_depth < MAX_BORROW_PIPE_DEPTH => {
                eval_stage_borrow_next(ast, conts, at, borrow_depth, item, stop, sink)?;
                return Ok(());
            }
            ContKind::Bind(bind_input) => {
                let prev = ast.cur;
                ast.cur = cont.env;
                let end_39__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_39: {
                    match run_bind_limited(ast, cont, bind_input, conts, at + 1, item, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'defer_39 rt::Flow::Return(Err(e)),
                    };
                    break 'defer_39 rt::Flow::Return(Ok(()));
                };
                ast.cur = prev;
                match end_39__ {
                    rt::Flow::Return(v) => return v,
                }
            }
            _ => {}
        }
    }
    eval_pipe_limited(ast, conts, at, item, stop, sink)
}

/// `.[]` streamed: one element into the rest of the pipe at a time, so `first(.[])` never
/// materializes the whole array.
pub(crate) fn iterate_limited(
    ast: &mut Ast,
    v: &Value,
    optional: bool,
    conts: &Vec<Cont>,
    at: u64,
    borrow_depth: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    match v {
        Value::List(items) => {
            for i in 0..items.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                emit_iter_item(ast, conts, at, borrow_depth, &items[i as usize], stop, sink)?;
            }
            Ok(())
        }
        Value::Object(JsonObj { values, .. }) => {
            for i in 0..values.len() as u64 {
                if sink_reached(sink, stop) {
                    return Ok(());
                }
                emit_iter_item(
                    ast,
                    conts,
                    at,
                    borrow_depth,
                    &values[i as usize],
                    stop,
                    sink,
                )?;
            }
            Ok(())
        }
        _ => {
            if !optional {
                fail_iterate(v)?;
            };
            Ok(())
        }
    }
}

/// `select(p)` streamed: the value passes once per truthy output of `p`, and the sink may stop
/// it at any point.
pub(crate) fn select_limited(
    ast: &mut Ast,
    cond: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    borrow_depth: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let hits: u64 = eval_truthy_count(ast, cond, v)?;
    let can_borrow: bool = at < conts.len() as u64
        && matches!(conts[at as usize].kind, ContKind::Step)
        && borrow_depth < MAX_BORROW_PIPE_DEPTH;
    let mut i: u64 = 0;
    while i < hits {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        if can_borrow {
            eval_stage_borrow_next(ast, conts, at, borrow_depth, v, stop, sink)?;
        } else {
            eval_pipe_limited(ast, conts, at, v, stop, sink)?;
        }
        i = i + 1;
    }
    Ok(())
}

/// A bare filter-parameter reference under a limit: the closed-over body runs in the frame it was
/// written in, limited, with the caller's continuation.
pub(crate) fn eval_call_param_limited(
    ast: &mut Ast,
    holder: u64,
    slot: u64,
    conts: &Vec<Cont>,
    at: u64,
    v: &Value,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let hf = frame_at(ast, holder);
    if slot >= ast.frames[hf as usize].funcs.len() as u64 {
        return Err(runtime("internal: unknown filter parameter"));
    }
    let closure: FuncVal = ast.frames[hf as usize].funcs[slot as usize];
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    let prev_depth: u64 = ast.depth;
    let prev_cur: u64 = ast.cur;
    ast.depth = prev_depth + 1;
    ast.cur = closure.env;
    let failed: Option<Fault> = match 'try_43: {
        match eval_stage_limited(ast, closure.body, conts, at, v, stop, sink) {
            Ok(v) => v,
            Err(e) => break 'try_43 Err(e),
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
    ast.cur = prev_cur;
    ast.depth = prev_depth;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}
