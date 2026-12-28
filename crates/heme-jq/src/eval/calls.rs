//! `apps/bjq/eval/calls.blood`.
use crate::*;

/// `error(v)`: remember the typed payload and fail with its message text. The innermost `try`
/// that catches the fault pops exactly this value; a fault the evaluator raises itself (dividing
/// by zero, indexing a number) pushes nothing and `catch` sees jq's message string.
pub(crate) fn raise_error_value(ast: &mut Ast, v: Value) -> Fault {
    let msg = error_message(&v);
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
    Some(ast.error_values.pop().expect("pop of an empty buffer"))
}

/// Pops the typed payload of a caught `error(v)`, or wraps an internal fault's message string.
#[inline]
pub(crate) fn take_caught_arg(ast: &mut Ast, err_msg: Str) -> Value {
    match take_error_value(ast) {
        Some(v) => v,
        None => Value::Str(err_msg),
    }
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

/// Pushes a call frame on `ast.frames` without consuming a native-stack depth slot; shared by
/// [[open_call_for]] (native recursion) and [[open_call_heap]] (iterative trampolines / TCO).
pub(crate) fn push_call_frame(ast: &mut Ast, holder: u64, funcs: Vec<FuncVal>) -> u64 {
    let frame = ast.frames.len() as u64;
    let parent = frame_at(ast, holder);
    ast.frames.push_grown(Frame {
        parent,
        vars: Vec::new(),
        funcs,
    });
    frame
}

pub(crate) fn open_call_heap(ast: &mut Ast, holder: u64, call_id: NodeId, need_funcs: bool) -> u64 {
    let funcs: Vec<FuncVal> = if need_funcs {
        let n = call_arg_len(ast, call_id);
        let mut fs = Vec::with_capacity(n as usize);
        for i in 0..n {
            fs.push_grown(FuncVal {
                body: call_arg_at(ast, call_id, i),
                env: ast.cur,
            });
        }
        fs
    } else {
        Vec::new()
    };
    push_call_frame(ast, holder, funcs)
}

#[inline]
pub(crate) fn call_arg_len(ast: &Ast, call_id: NodeId) -> u64 {
    match &ast.nodes[call_id.raw as usize] {
        Node::CallUser { args, .. } => args.len() as u64,
        _ => 0,
    }
}

#[inline]
pub(crate) fn call_arg_at(ast: &Ast, call_id: NodeId, i: u64) -> NodeId {
    match &ast.nodes[call_id.raw as usize] {
        Node::CallUser { args, .. } => args[i as usize],
        _ => call_id,
    }
}

#[inline]
pub(crate) fn all_val_args_single(ast: &Ast, func: u64, call_id: NodeId) -> bool {
    let n = ast.funcs[func as usize].params.len() as u64;
    for i in 0..n {
        if matches!(
            ast.funcs[func as usize].params[i as usize].kind,
            ParamKind::Filter
        ) {
            continue;
        }
        if multiple(&ast.flow, call_arg_at(ast, call_id, i)) {
            return false;
        }
    }
    true
}

#[inline]
pub(crate) fn has_bind_memo_from(ast: &Ast, frame: u64) -> bool {
    let n = ast.bind_memo.len() as u64;
    n > 0 && ast.bind_memo[(n - 1) as usize].frame >= frame
}

/// Evaluates a `Flow.Single` node without touching `scratch` on [[eval_one_fast]] hits, reusing
/// the caller-owned `scratch` buffer only for `.General` nodes.
#[inline]
pub(crate) fn eval_single_scratch(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    scratch: &mut Vec<Value>,
) -> Result<Option<Value>, Fault> {
    match eval_one_fast(ast, id, input)? {
        OneStep::Emit(v) => Ok(Some(v)),
        OneStep::Empty => Ok(None),
        OneStep::General(rem) => {
            eval_into_general(ast, rem, input, scratch)?;
            if scratch.is_empty() {
                Ok(None)
            } else {
                Ok(Some(scratch.pop().expect("pop of an empty buffer")))
            }
        }
    }
}

/// Fills all value parameters of `call_id` directly from `ast.nodes` without cloning `args`.
/// Caller guarantees every value parameter is `Flow.Single`.
pub(crate) fn fill_scalar_call_args(
    ast: &mut Ast,
    func: u64,
    frame: u64,
    call_id: NodeId,
    input: &Value,
    scratch: &mut Vec<Value>,
) -> Result<Option<NodeId>, Fault> {
    let n = ast.funcs[func as usize].params.len() as u64;
    for i in 0..n {
        if matches!(
            ast.funcs[func as usize].params[i as usize].kind,
            ParamKind::Filter
        ) {
            continue;
        }
        let expr = call_arg_at(ast, call_id, i);
        let Some(val) = eval_single_scratch(ast, expr, input, scratch)? else {
            return Ok(None);
        };
        ast.frames[frame as usize].vars.push_grown(val);
    }
    Ok(Some(ast.funcs[func as usize].body))
}

/// Replaces `dst` with the freshly filled top frame `dst + 1` for a tail call whose callee
/// captures no closures and whose lexical parent strictly precedes `dst`.
pub(crate) fn replace_tail_frame(ast: &mut Ast, dst: u64) {
    let next = ast.frames.pop().expect("pop of an empty buffer");
    let old = std::mem::replace(&mut ast.frames[dst as usize], next);
    let mut vs = old.vars;
    while !vs.is_empty() {
        drop_value_iter(vs.pop().expect("pop of an empty buffer"));
    }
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
    let frame = push_call_frame(ast, holder, funcs);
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
                let Some(val) = eval_one(ast, expr, input)? else {
                    return Ok(CallStep::Empty);
                };
                ast.frames[frame as usize].vars.push_grown(val);
            }
        }
    }
    Ok(CallStep::Ready(ast.funcs[func as usize].body))
}

/// Evaluates a `Flow.Single` user call without cloning `args` or allocating an output buffer,
/// reusing the frame in place for tail calls through `if`/`elif`/`else` when the callee captures
/// no filter parameters.
pub(crate) fn eval_user_call_one(
    ast: &mut Ast,
    call_id: NodeId,
    func: u64,
    holder: u64,
    input: &Value,
) -> Result<Option<Value>, Fault> {
    if ast.depth >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    let top_call = ast.depth == 0;
    let caller = ast.cur;
    let frame = {
        let need_funcs = ast.funcs[func as usize].has_call_param;
        open_call_heap(ast, holder, call_id, need_funcs)
    };
    ast.depth += 1;
    let end_12__ = {
        let mut scratch = Vec::new();
        let end_13__ = 'defer_13: {
            let Some(first_body) =
                (match fill_scalar_call_args(ast, func, frame, call_id, input, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e),
                })
            else {
                break 'defer_13 Ok(None);
            };
            let mut cur_body = first_body;
            let mut tail_steps: u64 = 0;
            let res: Option<Value> = loop {
                ast.cur = frame;
                while let Node::If { cond, then, els } = ast.nodes[cur_body.raw as usize] {
                    let Some(cv) = (match eval_single_scratch(ast, cond, input, &mut scratch) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    }) else {
                        break 'defer_13 Ok(None);
                    };
                    let ok = truthy(&cv);
                    drop_value_iter(cv);
                    cur_body = if ok { then } else { els };
                }
                if let Node::CallUser {
                    func: nf,
                    holder: nh,
                    ..
                } = ast.nodes[cur_body.raw as usize]
                    && !ast.funcs[nf as usize].has_call_param
                    && frame + 1 == ast.frames.len() as u64
                    && frame_at(ast, nh) < frame
                    && !has_bind_memo_from(ast, frame)
                {
                    if tail_steps >= MAX_LOOP_STEPS {
                        break 'defer_13 Err(runtime("recursion limit exceeded"));
                    }
                    tail_steps += 1;
                    let next_f = open_call_heap(ast, nh, cur_body, false);
                    let Some(nb) = (match fill_scalar_call_args(
                        ast,
                        nf,
                        next_f,
                        cur_body,
                        input,
                        &mut scratch,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    }) else {
                        break 'defer_13 Ok(None);
                    };
                    replace_tail_frame(ast, frame);
                    cur_body = nb;
                    continue;
                }
                break match eval_single_scratch(ast, cur_body, input, &mut scratch) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e),
                };
            };
            if ast.max_depth_ub >= MAX_TREE_DEPTH {
                let Some(v) = res else {
                    break 'defer_13 Ok(None);
                };
                if top_call || has_depth_at_least(&v, FAST_WALK_DEPTH) {
                    break 'defer_13 Ok(Some(
                        match check_owned_depth_tracked(ast, v, MAX_TREE_DEPTH) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        },
                    ));
                }
                break 'defer_13 Ok(Some(v));
            }
            Ok(res)
        };
        if !scratch.is_empty() {
            drain_buf_iter(&mut scratch);
        }
        end_13__
    };
    close_call(ast, frame, caller);
    end_12__
}

pub(crate) fn eval_user_call(
    ast: &mut Ast,
    id: NodeId,
    func: u64,
    holder: u64,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if multiple(&ast.flow, id) {
        let before = out.len() as u64;
        eval_limited_buf(ast, id, input, None, out)?;
        guard_buf_depths(ast, out, before)?;
        return Ok(());
    }
    if let Some(v) = eval_user_call_one(ast, id, func, holder, input)? {
        out.push_grown(v);
    };
    Ok(())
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
    if is_cheap_value(&input) || !reads_dot_at(ast, id) {
        let mut input_scope = Scoped::new(input, drop_value_iter);
        let input = &mut *input_scope;
        eval_user_call(ast, id, func, holder, input, out)?;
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
    let end_16__ = 'defer_16: {
        let step = match call_step_args(ast, func, frame, 0, args, &input) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(input);
                break 'defer_16 Err(err);
            }
        };
        match step {
            CallStep::Empty => drop_value_iter(input),
            CallStep::Ready(body) => {
                ast.cur = frame;
                match eval_owned_into(ast, body, input, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                };
            }
            CallStep::Branch { .. } => {
                drop_value_iter(input);
                break 'defer_16 Err(runtime("internal: generator argument in a scalar call"));
            }
        }
        if ast.max_depth_ub >= MAX_TREE_DEPTH {
            if top_call {
                match check_buf_depths_tracked(ast, out, before, MAX_TREE_DEPTH) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                };
            } else {
                match guard_buf_depths(ast, out, before) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                };
            }
        };
        Ok(())
    };
    close_call(ast, frame, caller);
    end_16__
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
    let end_17__ = 'defer_17: {
        match match call_step(ast, func, frame, start, input) {
            Ok(v) => v,
            Err(e) => break 'defer_17 Err(e),
        } {
            CallStep::Empty => Ok(()),
            CallStep::Ready(body) => {
                ast.cur = frame;
                eval_stage_limited(ast, body, conts, at, input, stop, sink)
            }
            CallStep::Branch { expr, next } => {
                if ast.products >= ast.max_depth {
                    break 'defer_17 Err(runtime("recursion limit exceeded"));
                }
                ast.products += 1;
                let slot = ast.binds.len() as u64;
                ast.binds.push_grown(clone_value(input));
                let end_18__ = {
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
                end_18__
            }
        }
    };
    {
        ast.cur = caller;
        truncate_vec_values_iter(&mut ast.frames[frame as usize].vars, saved);
    }
    end_17__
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
    let failed: Option<Fault> = match 'try_19: {
        match eval_into(ast, closure.body, input, out) {
            Ok(v) => v,
            Err(e) => break 'try_19 Err(e),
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
    let failed: Option<Fault> = match 'try_20: {
        match eval_owned_into(ast, closure.body, input, out) {
            Ok(v) => v,
            Err(e) => break 'try_20 Err(e),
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
    let end_21__ = 'defer_21: {
        let conts: Vec<Cont> = vec![Cont {
            id,
            env,
            kind: ContKind::Reduce(slot),
        }];
        let mut sink = sink_buf(Vec::new());
        let failed: Option<Fault> = {
            let _layer_23 = DiscardStdio::provide();

            match 'try_22: {
                match eval_stage_limited(ast, expr, &conts, 0, input, None, &mut sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err),
            }
        };
        if let Some(err) = &failed {
            Fold::drain_iter(&mut ast.folds[slot as usize]);
            break 'defer_21 Err(err.clone());
        }
        end_fold(ast, slot)
    };
    ast.folds.truncate(slot as usize);
    end_21__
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
    let end_24__ = {
        let mut held = eval_held(ast, init, input, &mut inits);
        let end_25__ = 'defer_25: {
            for i in 0..inits.len() as u64 {
                out.push_grown(
                    match {
                        let env = ast.cur;
                        eval_reduce_one(ast, id, env, expr, clone_value(&inits[i as usize]), input)
                    } {
                        Ok(v) => v,
                        Err(e) => break 'defer_25 Err(e),
                    },
                );
            }
            raise_held(ast, &mut held)
        };
        drop_held_fault(&mut held);
        end_25__
    };
    drain_buf_iter(&mut inits);
    end_24__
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
    let end_27__ = 'defer_27: {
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
                Err(e) => break 'defer_27 Err(e),
            };
        }
        ast.max_depth_ub = ext_ub;
        Ok(())
    };
    drop_held_fault(&mut held);
    end_27__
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
        let end_28__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_28: {
            match reduce_fold_step(ast, slot, *update) {
                Ok(v) => v,
                Err(e) => break 'defer_28 rt::Flow::Return(Err(e)),
            };
            break 'defer_28 rt::Flow::Return(Ok(()));
        };
        pop_frame(ast, frame, prev);
        match end_28__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut holder = vec![row];
    let end_29__ = {
        {
            let _layer_31 = DiscardStdio::provide();

            let mut sink = sink_buf(Vec::new());
            let end_30__ = {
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
            end_30__
        }
    };
    drain_buf_iter(&mut holder);
    end_29__
}
