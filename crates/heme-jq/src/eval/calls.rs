//! `apps/bjq/eval/calls.blood`.
use crate::*;

/// `error(v)`: remember the typed payload and fail with its message text. The innermost `try`
/// that catches the fault pops exactly this value; a fault the evaluator raises itself (dividing
/// by zero, indexing a number) pushes nothing and `catch` sees jq's message string.
pub(crate) fn raise_error_value(ast: &mut Ast, v: Value, msg: Str) -> Fault {
    ast.error_values.push_grown(v);
    runtime(&msg)
}

/// Drops a raised `error(v)` payload that no `try` caught (a document's runtime fault
/// recovered by the stream loop). Without this, document 2's `try (1/0) catch .` would find
/// document 1's uncaught payload on the stack and hand it to `catch` as if it were its own.
pub fn clear_error_values(ast: &mut Ast) {
    truncate_vec_values_iter(&mut ast.error_values, 0);
    ast.try_escape = None;
}

/// The payload of the runtime fault just caught, when the fault came from `error(v)`.
pub(crate) fn take_error_value(ast: &mut Ast) -> Option<Value> {
    if ast.error_values.is_empty() {
        return None;
    }
    let last: u64 = ast.error_values.len() as u64 - 1;
    let v: Value = clone_value(&ast.error_values[last as usize]);
    truncate_vec_values_iter(&mut ast.error_values, last);
    Some(v)
}

/// A fault raised partway through a generator, held until the values made before it have run.
/// Its payload leaves `ast.error_values` meanwhile, so a `catch` that one of those values
/// reaches cannot take it.
#[derive(Debug)]
pub(crate) struct HeldFault {
    pub(crate) err: Fault,
    pub(crate) payload: Option<Value>,
}

pub(crate) fn hold_fault(ast: &mut Ast, err: Fault) -> HeldFault {
    HeldFault {
        err,
        payload: take_error_value(ast),
    }
}

pub(crate) fn drop_held_fault(held: &mut Option<HeldFault>) {
    if let Some(HeldFault { payload, .. }) = std::mem::replace(held, None) {
        drop_opt_value_iter(payload);
    }
}

pub(crate) fn raise_held(ast: &mut Ast, held: &mut Option<HeldFault>) -> Result<(), Fault> {
    let Some(HeldFault { err, payload }) = std::mem::replace(held, None) else {
        return Ok(());
    };
    if let Some(v) = payload {
        observe_value_depth(ast, &v);
        ast.error_values.push_grown(v);
    }
    Err(err)
}

/// [[eval_into]] for a caller that collects a generator before using it: `out` keeps the values
/// made before a fault, and the caller raises the fault once they have run. A generator is
/// streamed, because [[eval_into]] collects operands of its own that a fault would lose.
pub(crate) fn eval_held(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Option<HeldFault> {
    match 'try_1: {
        if multiple(&ast.flow, id) {
            match eval_limited_buf(ast, id, input, None, out) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        } else {
            match eval_into(ast, id, input, out) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(hold_fault(ast, err)),
    }
}

/// [[eval_held]] on an owned input.
pub(crate) fn eval_owned_held(
    ast: &mut Ast,
    id: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Option<HeldFault> {
    match 'try_2: {
        if multiple(&ast.flow, id) {
            match eval_limited_drop_owned(ast, id, input, out) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        } else {
            match eval_owned_into(ast, id, input, out) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(hold_fault(ast, err)),
    }
}

/// The frame `levels` lexically enclosing frames out from the one being evaluated.
pub(crate) fn frame_at(ast: &Ast, levels: u64) -> u64 {
    frame_at_from(ast, ast.cur, levels)
}

pub(crate) fn frame_at_from(ast: &Ast, start: u64, levels: u64) -> u64 {
    let mut id: u64 = start;
    for _ in 0..levels {
        id = ast.frames[id as usize].parent;
    }
    id
}

pub(crate) fn resolve_env_var_ref(ast: &Ast, id: NodeId) -> Option<(u64, u64)> {
    match &ast.nodes[id.raw as usize] {
        Node::EnvVar { levels, slot } => {
            let fr = frame_at(ast, *levels);
            if *slot < ast.frames[fr as usize].vars.len() as u64 {
                Some((fr, *slot))
            } else {
                None
            }
        }
        Node::CallParam { holder, slot, .. } => {
            if ast.depth >= ast.max_depth {
                return None;
            }
            let hf = frame_at(ast, *holder);
            if *slot >= ast.frames[hf as usize].funcs.len() as u64 {
                return None;
            }
            let closure = ast.frames[hf as usize].funcs[*slot as usize];
            if let Node::EnvVar {
                levels,
                slot: vslot,
            } = &ast.nodes[closure.body.raw as usize]
            {
                let fr = frame_at_from(ast, closure.env, *levels);
                if *vslot < ast.frames[fr as usize].vars.len() as u64 {
                    return Some((fr, *vslot));
                }
            }
            None
        }
        _ => None,
    }
}

/// Opens a frame and makes it current; `pop_frame` closes it.
pub(crate) fn push_frame(ast: &mut Ast, parent: u64, vars: Vec<Value>, funcs: Vec<FuncVal>) -> u64 {
    let id: u64 = ast.frames.len() as u64;
    ast.frames.push_grown(Frame {
        parent,
        vars,
        funcs,
    });
    ast.cur = id;
    id
}

pub(crate) fn pop_frame(ast: &mut Ast, id: u64, prev: u64) {
    ast.cur = prev;
    while ast.frames.len() as u64 > id {
        let f = ast.frames.pop().expect("pop of an empty buffer");
        let mut vs = f.vars;
        while !vs.is_empty() {
            drop_value_iter(vs.pop().expect("pop of an empty buffer"));
        }
    }
}

/// A definition is resolved at parse time. Only an invocation needs a
/// frame. Its parent is the lexical environment of the definition; each
/// argument is a closure over the caller, even when it also binds `$x`.
pub(crate) fn open_call(ast: &mut Ast, holder: u64, args: &Vec<NodeId>) -> Result<u64, Fault> {
    open_call_for(ast, holder, args, true)
}

pub(crate) fn open_call_for(
    ast: &mut Ast,
    holder: u64,
    args: &Vec<NodeId>,
    need_funcs: bool,
) -> Result<u64, Fault> {
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    let frame = ast.frames.len() as u64;
    let parent = frame_at(ast, holder);
    let funcs = if need_funcs && !args.is_empty() {
        let mut fs = Vec::with_capacity(args.len());
        for &arg in args.iter() {
            fs.push_grown(FuncVal {
                body: arg,
                env: ast.cur,
            });
        }
        fs
    } else {
        Vec::new()
    };
    ast.frames.push_grown(Frame {
        parent,
        vars: Vec::new(),
        funcs,
    });
    ast.depth += 1;
    Ok(frame)
}

pub(crate) fn close_call(ast: &mut Ast, frame: u64, caller: u64) {
    pop_frame(ast, frame, caller);
    ast.depth -= 1;
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CallStep {
    Empty,
    Ready(NodeId),
    Branch { expr: NodeId, next: u64 },
}

/// Fill ordinary value parameters in a loop. At the first generator
/// suspend with the next parameter number. A call with a thousand
/// scalar arguments uses no more native stack than a call with one.
pub(crate) fn call_step(
    ast: &mut Ast,
    func: u64,
    frame: u64,
    start: u64,
    input: &Value,
) -> Result<CallStep, Fault> {
    let empty_args: Vec<NodeId> = Vec::new();
    call_step_args(ast, func, frame, start, &empty_args, input)
}

pub(crate) fn call_step_args(
    ast: &mut Ast,
    func: u64,
    frame: u64,
    start: u64,
    args: &Vec<NodeId>,
    input: &Value,
) -> Result<CallStep, Fault> {
    for i in start..ast.funcs[func as usize].params.len() as u64 {
        if matches!(
            ast.funcs[func as usize].params[i as usize].kind,
            ParamKind::Filter
        ) {
            continue;
        }
        let expr = if i < ast.frames[frame as usize].funcs.len() as u64 {
            ast.frames[frame as usize].funcs[i as usize].body
        } else {
            args[i as usize]
        };
        if multiple(&ast.flow, expr) {
            return Ok(CallStep::Branch { expr, next: i + 1 });
        }
        match &ast.nodes[expr.raw as usize] {
            Node::Literal(value) => ast.frames[frame as usize]
                .vars
                .push_grown(clone_value(value)),
            Node::Var(index) => ast.frames[frame as usize]
                .vars
                .push_grown(clone_value(&ast.vars[*index as usize].value)),
            Node::EnvVar { levels, slot } => {
                let fr = frame_at(ast, *levels);
                if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                    return Err(runtime("internal: unbound variable"));
                }
                let val = clone_value(&ast.frames[fr as usize].vars[*slot as usize]);
                ast.frames[frame as usize].vars.push_grown(val);
            }
            _ => {
                let mut one = Vec::new();
                let end_8__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_8: {
                    rt::Flow::Value({
                        match eval_into(ast, expr, input, &mut one) {
                            Ok(v) => v,
                            Err(e) => break 'defer_8 rt::Flow::Return(Err(e)),
                        };
                        if one.is_empty() {
                            break 'defer_8 rt::Flow::Return(Ok(CallStep::Empty));
                        }
                        reverse_buf(&mut one);
                        ast.frames[frame as usize]
                            .vars
                            .push_grown(one.pop().expect("pop of an empty buffer"));
                    })
                };
                drain_buf_iter(&mut one);
                match end_8__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
        }
    }
    Ok(CallStep::Ready(ast.funcs[func as usize].body))
}

pub(crate) fn eval_user_call(
    ast: &mut Ast,
    id: NodeId,
    func: u64,
    holder: u64,
    args: &Vec<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let before = out.len() as u64;
    if multiple(&ast.flow, id) {
        eval_limited_buf(ast, id, input, None, out)?;
        guard_buf_depths(ast, out, before)?;
        return Ok(());
    }
    let top_call = ast.depth == 0;
    let caller = ast.cur;
    let frame = {
        let need_funcs = ast.funcs[func as usize].has_call_param;
        open_call_for(ast, holder, args, need_funcs)
    }?;
    let end_9__ = 'defer_9: {
        match match call_step_args(ast, func, frame, 0, args, input) {
            Ok(v) => v,
            Err(e) => break 'defer_9 Err(e),
        } {
            CallStep::Empty => {}
            CallStep::Ready(body) => {
                ast.cur = frame;
                match eval_into(ast, body, input, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 Err(e),
                };
            }
            CallStep::Branch { .. } => {
                break 'defer_9 Err(runtime("internal: generator argument in a scalar call"));
            }
        }
        if ast.max_depth_ub >= MAX_TREE_DEPTH {
            if top_call {
                match check_buf_depths_tracked(ast, out, before, MAX_TREE_DEPTH) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 Err(e),
                };
            } else {
                match guard_buf_depths(ast, out, before) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 Err(e),
                };
            }
        };
        Ok(())
    };
    close_call(ast, frame, caller);
    end_9__
}

pub(crate) fn eval_user_call_owned_into(
    ast: &mut Ast,
    id: NodeId,
    func: u64,
    holder: u64,
    args: &Vec<NodeId>,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let before = out.len() as u64;
    if multiple(&ast.flow, id) {
        eval_limited_drop_owned(ast, id, input, out)?;
        guard_buf_depths(ast, out, before)?;
        return Ok(());
    }
    let top_call = ast.depth == 0;
    let caller = ast.cur;
    let frame = match {
        let need_funcs = ast.funcs[func as usize].has_call_param;
        open_call_for(ast, holder, args, need_funcs)
    } {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(input);
            return Err(err.clone());
        }
    };
    let end_10__ = 'defer_10: {
        let step = match call_step_args(ast, func, frame, 0, args, &input) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(input);
                break 'defer_10 Err(err);
            }
        };
        match step {
            CallStep::Empty => drop_value_iter(input),
            CallStep::Ready(body) => {
                ast.cur = frame;
                match eval_owned_into(ast, body, input, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                };
            }
            CallStep::Branch { .. } => {
                drop_value_iter(input);
                break 'defer_10 Err(runtime("internal: generator argument in a scalar call"));
            }
        }
        if ast.max_depth_ub >= MAX_TREE_DEPTH {
            if top_call {
                match check_buf_depths_tracked(ast, out, before, MAX_TREE_DEPTH) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                };
            } else {
                match guard_buf_depths(ast, out, before) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                };
            }
        };
        Ok(())
    };
    close_call(ast, frame, caller);
    end_10__
}

pub(crate) fn call_arguments(
    ast: &mut Ast,
    func: u64,
    frame: u64,
    start: u64,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let caller = ast.cur;
    let saved = ast.frames[frame as usize].vars.len() as u64;
    let end_11__ = 'defer_11: {
        match match call_step(ast, func, frame, start, input) {
            Ok(v) => v,
            Err(e) => break 'defer_11 Err(e),
        } {
            CallStep::Empty => Ok(()),
            CallStep::Ready(body) => {
                ast.cur = frame;
                eval_stage_limited(ast, body, conts, at, input, stop, sink)
            }
            CallStep::Branch { expr, next } => {
                if ast.products >= ast.max_depth {
                    break 'defer_11 Err(runtime("recursion limit exceeded"));
                }
                ast.products += 1;
                let slot = ast.binds.len() as u64;
                ast.binds.push_grown(clone_value(input));
                let end_12__ = {
                    let kind = ContKind::Parameter {
                        slot,
                        func,
                        frame,
                        next,
                    };
                    let rest = conts_prefix(
                        Cont {
                            id: expr,
                            env: caller,
                            kind,
                        },
                        conts,
                        at,
                    );
                    eval_stage_limited(ast, expr, &rest, 0, input, stop, sink)
                };
                {
                    truncate_vec_values_iter(&mut ast.binds, slot);
                    ast.products -= 1;
                }
                end_12__
            }
        }
    };
    {
        ast.cur = caller;
        truncate_vec_values_iter(&mut ast.frames[frame as usize].vars, saved);
    }
    end_11__
}

/// A bare reference to a filter parameter: the argument it closed over runs in the frame it was
/// written in (its own frame chain), which is the caller's frame at the reference site.
pub(crate) fn eval_call_param(
    ast: &mut Ast,
    holder: u64,
    slot: u64,
    input: &Value,
    out: &mut Vec<Value>,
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
    let failed: Option<Fault> = match 'try_13: {
        match eval_into(ast, closure.body, input, out) {
            Ok(v) => v,
            Err(e) => break 'try_13 Err(e),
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

pub(crate) fn eval_call_param_owned_into(
    ast: &mut Ast,
    id: NodeId,
    holder: u64,
    slot: u64,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if multiple(&ast.flow, id) {
        eval_limited_drop_owned(ast, id, input, out)?;
        return Ok(());
    }
    let hf = frame_at(ast, holder);
    if slot >= ast.frames[hf as usize].funcs.len() as u64 {
        drop_value_iter(input);
        return Err(runtime("internal: unknown filter parameter"));
    }
    let closure: FuncVal = ast.frames[hf as usize].funcs[slot as usize];
    if multiple(&ast.flow, closure.body) {
        eval_borrowed_drop_owned(ast, id, input, out)?;
        return Ok(());
    }
    if ast.depth >= ast.max_depth {
        drop_value_iter(input);
        return Err(runtime("recursion limit exceeded"));
    }
    let prev_depth: u64 = ast.depth;
    let prev_cur: u64 = ast.cur;
    ast.depth = prev_depth + 1;
    ast.cur = closure.env;
    let failed: Option<Fault> = match 'try_14: {
        match eval_owned_into(ast, closure.body, input, out) {
            Ok(v) => v,
            Err(e) => break 'try_14 Err(e),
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

pub(crate) fn eval_reduce_one(
    ast: &mut Ast,
    id: NodeId,
    env: u64,
    expr: NodeId,
    initial: Value,
    input: &Value,
) -> Result<Value, Fault> {
    let slot = begin_fold(ast, initial)?;
    let end_15__ = 'defer_15: {
        let conts: Vec<Cont> = vec![Cont {
            id,
            env,
            kind: ContKind::Reduce(slot),
        }];
        let mut sink = sink_buf(Vec::new());
        let failed: Option<Fault> = {
            let _layer_17 = DiscardStdio::provide();

            match 'try_16: {
                match eval_stage_limited(ast, expr, &conts, 0, input, None, &mut sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err),
            }
        };
        if let Some(err) = &failed {
            Fold::drain_iter(&mut ast.folds[slot as usize]);
            break 'defer_15 Err(err.clone());
        }
        end_fold(ast, slot)
    };
    ast.folds.truncate(slot as usize);
    end_15__
}

/// `reduce` consumes its generator once per initial value. Only the carried state
/// survives a step: even a generated range never becomes an intermediate array.
pub(crate) fn eval_reduce_into(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let Node::Reduce { expr, init, .. } = ast.nodes[id.raw as usize] else {
        return Err(runtime("Invalid reduce"));
    };
    if multiple(&ast.flow, init) {
        eval_limited_buf(ast, id, input, None, out)?;
        return Ok(());
    }
    let mut inits = Vec::new();
    let end_18__ = {
        let mut held = eval_held(ast, init, input, &mut inits);
        let end_19__ = 'defer_19: {
            for i in 0..inits.len() as u64 {
                out.push_grown(
                    match {
                        let env = ast.cur;
                        eval_reduce_one(ast, id, env, expr, clone_value(&inits[i as usize]), input)
                    } {
                        Ok(v) => v,
                        Err(e) => break 'defer_19 Err(e),
                    },
                );
            }
            raise_held(ast, &mut held)
        };
        drop_held_fault(&mut held);
        end_19__
    };
    drain_buf_iter(&mut inits);
    end_18__
}

pub(crate) fn begin_fold(ast: &mut Ast, initial: Value) -> Result<u64, Fault> {
    let slot = ast.folds.len() as u64;
    ast.folds.push_grown(Fold::new(initial)?);
    Ok(slot)
}

pub(crate) fn end_fold(ast: &mut Ast, slot: u64) -> Result<Value, Fault> {
    let acc_ub = ast.folds[slot as usize].acc_ub;
    let val = Fold::take_value(&mut ast.folds[slot as usize]);
    if acc_ub > ast.max_depth_ub {
        ast.max_depth_ub = acc_ub;
    }
    if acc_ub >= MAX_TREE_DEPTH {
        return check_owned_depth_tracked(ast, val, MAX_TREE_DEPTH);
    }
    Ok(val)
}

pub(crate) fn reduce_fold_step(ast: &mut Ast, slot: u64, update: NodeId) -> Result<(), Fault> {
    let (mut made, ext_ub, updates_ub, mut held) = fold_updates(ast, slot, update)?;
    let end_21__ = 'defer_21: {
        let next = if made.is_empty() {
            Value::Null
        } else {
            made.pop().expect("pop of an empty buffer")
        };
        drain_buf_iter(&mut made);
        ast.folds[slot as usize].acc_ub = updates_ub;
        Fold::put_scratch(&mut ast.folds[slot as usize], made);
        Fold::put_value(&mut ast.folds[slot as usize], next);
        if matches!(held, Some(_)) {
            match raise_held(ast, &mut held) {
                Ok(v) => v,
                Err(e) => break 'defer_21 Err(e),
            };
        }
        ast.max_depth_ub = ext_ub;
        Ok(())
    };
    drop_held_fault(&mut held);
    end_21__
}

/// The same transition handles a generated row and a decoded input document.
pub(crate) fn reduce_row(ast: &mut Ast, id: NodeId, slot: u64, row: Value) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    let Node::Reduce {
        pattern, update, ..
    } = (unsafe { rt::held(&ast.nodes[id.raw as usize]) })
    else {
        return Err(runtime("Invalid reduce"));
    };
    if let Pattern::Var(var_slot) = pattern {
        let prev = ast.cur;
        let frame = push_frame(
            ast,
            prev,
            single_var_frame_owned(*var_slot, row),
            Vec::new(),
        );
        let end_22__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_22: {
            match reduce_fold_step(ast, slot, *update) {
                Ok(v) => v,
                Err(e) => break 'defer_22 rt::Flow::Return(Err(e)),
            };
            break 'defer_22 rt::Flow::Return(Ok(()));
        };
        pop_frame(ast, frame, prev);
        match end_22__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut holder = vec![row];
    let end_23__ = {
        {
            let _layer_25 = DiscardStdio::provide();

            let mut sink = sink_buf(Vec::new());
            let end_24__ = {
                {
                    let env = ast.cur;
                    run_pattern_arms(
                        ast,
                        id,
                        env,
                        PatBody::Reduce {
                            fold: slot,
                            update: *update,
                        },
                        &no_conts(),
                        0,
                        &Value::Null,
                        &holder[0],
                        None,
                        &mut sink,
                    )
                }
            };
            drain_buf_iter(&mut sink.items);
            end_24__
        }
    };
    drain_buf_iter(&mut holder);
    end_23__
}
