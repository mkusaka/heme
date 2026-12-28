//! `apps/bjq/eval.blood`.
use crate::*;

/// Maximum recursive depth for zero-copy borrowed pipe steps before switching to the iterative
/// owned loop so arbitrarily long flat chains (`.a.b.c...`) always use O(1) call stack.
pub(crate) const MAX_BORROW_PIPE_DEPTH: u64 = 64;

/// Flattens a nested `Node.Pipe` tree into reverse execution order (`steps[len - 1]` runs first,
/// `steps[0]` runs last) iteratively in O(1) call stack.
pub(crate) fn flatten_pipe(ast: &Ast, start: NodeId) -> Vec<NodeId> {
    let mut steps: Vec<NodeId> = Vec::new();
    let mut stack: Vec<NodeId> = Vec::new();
    stack.push_grown(start);
    while !stack.is_empty() {
        let last: u64 = stack.len() as u64 - 1;
        let cur: NodeId = stack[last as usize];
        stack.truncate(last as usize);
        match &ast.nodes[cur.raw as usize] {
            Node::Pipe { left, right } => {
                stack.push_grown(*left);
                stack.push_grown(*right);
            }
            Node::Identity => {}
            _ => steps.push_grown(cur),
        }
    }
    steps
}

pub(crate) fn drain_step(
    ast: &mut Ast,
    step: NodeId,
    src: Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut cur: Vec<Value> = src;
    if cur.is_empty() {
        return Ok(());
    }
    if cur.len() == 1 {
        eval_owned_into(ast, step, cur.pop().expect("pop of an empty buffer"), out)?;
        return Ok(());
    }
    reverse_buf(&mut cur);
    while !cur.is_empty() {
        eval_owned_into(ast, step, cur.pop().expect("pop of an empty buffer"), out)?;
    }
    Ok(())
}

/// Runs the remaining pipe steps `steps[start_at]` down to `steps[0]` against an owned intermediate
/// buffer, moving each value forward without cloning.
pub(crate) fn eval_pipe_tail(
    ast: &mut Ast,
    steps: &[NodeId],
    start_at: u64,
    init: Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut current: Vec<Value> = init;
    let mut at: u64 = start_at;
    loop {
        // Every value the previous stage made still runs through the rest of the pipe; the loop
        // ends only when there is nothing left to drain.
        if current.is_empty() {
            return Ok(());
        }
        if !ast.bind_memo.is_empty()
            && at >= 1
            && let Node::EnvVar { levels, slot } = &ast.nodes[steps[at as usize].raw as usize]
        {
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            if let Some(val) = bind_memo_hit(ast, fr, steps[(at - 1) as usize]) {
                let count = current.len() as u64;
                drain_buf_iter(&mut current);
                let mut next: Vec<Value> = Vec::new();
                buf_reserve(&mut next, count);
                for _ in 1u64..count {
                    next.push_grown(clone_value(&val));
                }
                next.push_grown(val);
                if at == 1 {
                    move_buf_into(next, out);
                    return Ok(());
                }
                current = next;
                at -= 2;
                continue;
            }
        }
        // Fuse `map(f) | length` and `[body] | length` inside the tail loop too.
        if !ast.effects && at >= 1 && is_length_call(ast, steps[(at - 1) as usize]) {
            let fused: bool = match ast.nodes[steps[at as usize].raw as usize] {
                Node::Call {
                    op: Builtin::Map,
                    arg: Some(_),
                } => true,
                Node::Array(..) => true,
                _ => false,
            };
            if fused {
                let mut next: Vec<Value> = Vec::new();
                buf_reserve(&mut next, current.len() as u64);
                for j in 0..current.len() as u64 {
                    let n: u64 = match ast.nodes[steps[at as usize].raw as usize] {
                        Node::Call { arg: Some(f), .. } => count_map(ast, f, &current[j as usize])?,
                        Node::Array(Some(b)) => eval_count(ast, b, &current[j as usize])?,
                        _ => 0,
                    };
                    next.push_grown(Value::Number(Number { text: u64_text(n) }));
                }
                if at == 1 {
                    move_buf_into(next, out);
                    return Ok(());
                }
                current = next;
                at = at - 2;
                continue;
            }
        }
        if !ast.effects
            && at >= 1
            && is_fused_array_add(ast, steps[at as usize], steps[(at - 1) as usize])
        {
            let body = array_body_of(ast, steps[at as usize]);
            let mut next = Vec::new();
            buf_reserve(&mut next, current.len() as u64);
            for j in 0..current.len() as u64 {
                let summed = match eval_array_add(ast, body, &current[j as usize]) {
                    Ok(v) => v,
                    Err(err) => {
                        drain_buf_iter(&mut next);
                        drain_buf_iter(&mut current);
                        return Err(err);
                    }
                };
                next.push_grown(summed);
            }
            drain_buf_iter(&mut current);
            if at == 1 {
                move_buf_into(next, out);
                return Ok(());
            }
            current = next;
            at -= 2;
            continue;
        }
        let step: NodeId = steps[at as usize];
        if at == 0 {
            drain_step(ast, step, current, out)?;
            return Ok(());
        }
        let mut next: Vec<Value> = Vec::new();
        drain_step(ast, step, current, &mut next)?;
        current = next;
        at = at - 1;
    }
}

#[inline]
pub(crate) fn pipe_last(steps: &[NodeId], pair_end: NodeId) -> NodeId {
    if !steps.is_empty() {
        steps[0]
    } else {
        pair_end
    }
}

#[inline]
pub(crate) fn eval_pipe_next(
    ast: &mut Ast,
    steps: &[NodeId],
    pair_end: NodeId,
    cur_at: u64,
    depth: u64,
    item: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if cur_at == 1 {
        eval_into(ast, pipe_last(steps, pair_end), item, out)
    } else {
        eval_pipe_slice_inner(
            ast,
            steps,
            pair_end,
            pair_end,
            cur_at - 1,
            depth + 1,
            item,
            out,
        )
    }
}

/// Evaluates `steps[at]` down to `steps[0]` against borrowed `input`, pushing outputs to `out`.
/// Streams borrowed fan-out steps (`.[]`, `.k`, `.[i]`, `select(p)`) without cloning parent values.
pub(crate) fn eval_pipe_slice(
    ast: &mut Ast,
    steps: &[NodeId],
    at: u64,
    depth: u64,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let z: NodeId = NodeId { raw: 0 };
    eval_pipe_slice_inner(ast, steps, z, z, at, depth, input, out)
}

pub(crate) fn eval_pipe_tail_or_last(
    ast: &mut Ast,
    steps: &[NodeId],
    pair_end: NodeId,
    start_at: u64,
    init: Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if start_at == 0 {
        drain_step(ast, pipe_last(steps, pair_end), init, out)
    } else {
        eval_pipe_tail(ast, steps, start_at, init, out)
    }
}

/// Evaluates a 2-step `left | right` pipe with zero `Vec<NodeId>` heap allocation.
pub(crate) fn eval_pipe_pair(
    ast: &mut Ast,
    left: NodeId,
    right: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let empty: Vec<NodeId> = Vec::new();
    eval_pipe_slice_inner(ast, &empty, left, right, 1, 0, input, out)
}

#[inline]
pub(crate) fn emit_fused_value(
    ast: &mut Ast,
    steps: &[NodeId],
    cur_at: u64,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if cur_at == 1 {
        out.push_grown(v);
        Ok(())
    } else {
        eval_pipe_tail(ast, steps, cur_at - 2, vec![v], out)
    }
}

#[inline]
pub(crate) fn emit_fused_count(
    ast: &mut Ast,
    steps: &[NodeId],
    cur_at: u64,
    total: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    emit_fused_value(
        ast,
        steps,
        cur_at,
        Value::Number(Number {
            text: u64_text(total),
        }),
        out,
    )
}

#[derive(Debug)]
pub(crate) enum PureVal {
    Emit(Value),
    Empty,
    Unhandled,
}

/// Evaluates a pure, read-only, zero-argument builtin against a borrowed `Value` without `mut ast`.
pub(crate) fn pure_var_builtin(op: Builtin, v: &Value) -> Result<PureVal, Fault> {
    match op {
        Builtin::Length => Ok(PureVal::Emit(length_value(v)?)),
        Builtin::Utf8bytelength => match v {
            Value::Str(value) => Ok(PureVal::Emit(Value::Number(Number {
                text: u64_text(value.len() as u64),
            }))),
            other => Err(runtime(&rt::text(&[
                &describe(other),
                &" only strings have UTF-8 byte length",
            ]))),
        },
        Builtin::Type => Ok(PureVal::Emit(Value::Str(type_name(v)))),
        Builtin::Empty => Ok(PureVal::Empty),
        Builtin::Not => Ok(PureVal::Emit(Value::Bool(!truthy(v)))),
        Builtin::Tostring => Ok(PureVal::Emit(Value::Str(match v {
            Value::Str(value) => rt::owned(&value),
            other => to_json_text(other),
        }))),
        Builtin::Tojson => Ok(PureVal::Emit(Value::Str(to_json_text(v)))),
        Builtin::Keys
        | Builtin::KeysUnsorted
        | Builtin::Tonumber
        | Builtin::Toboolean
        | Builtin::AsciiUpcase
        | Builtin::AsciiDowncase => {
            let mut tmp: Vec<Value> = Vec::new();
            match op {
                Builtin::Keys => keys_into(v, true, &mut tmp)?,
                Builtin::KeysUnsorted => keys_into(v, false, &mut tmp)?,
                Builtin::Tonumber => tonumber_into(v, &mut tmp)?,
                Builtin::Toboolean => toboolean_into(v, &mut tmp)?,
                Builtin::AsciiUpcase => ascii_case_into(v, false, &mut tmp)?,
                Builtin::AsciiDowncase => ascii_case_into(v, true, &mut tmp)?,
                _ => {}
            }
            Ok(PureVal::Emit(tmp.pop().expect("pop of an empty buffer")))
        }
        _ => Ok(PureVal::Unhandled),
    }
}

pub(crate) fn pure_memo_bit(op: Builtin) -> u64 {
    match op {
        Builtin::Length => 1,
        Builtin::Utf8bytelength => 2,
        Builtin::Type => 4,
        _ => 0,
    }
}

pub(crate) fn bind_memo_hit(ast: &Ast, fr: u64, next_id: NodeId) -> Option<Value> {
    if ast.bind_memo.is_empty() {
        return None;
    }
    let Node::Call { op, arg: None } = &ast.nodes[next_id.raw as usize] else {
        return None;
    };
    let mut i: u64 = ast.bind_memo.len() as u64;
    while i > 0 {
        i -= 1;
        let m = &ast.bind_memo[i as usize];
        if m.frame == fr && m.op == *op {
            return Some(clone_value(&m.value));
        }
    }
    None
}

pub(crate) fn scan_var_ops(
    ast: &Ast,
    id: NodeId,
    depth: u64,
    slot: u64,
    rec: u64,
    mask: &mut u64,
) -> bool {
    if rec >= 32 {
        return false;
    }
    let r = rec + 1;
    match &ast.nodes[id.raw as usize] {
        Node::FreshLabel
        | Node::Identity
        | Node::Recurse
        | Node::Field { .. }
        | Node::Index { .. }
        | Node::Slice { .. }
        | Node::Iterate(_)
        | Node::Literal(_)
        | Node::Var(_) => true,
        Node::EnvVar { levels, slot: s } => *levels != depth || *s != slot,
        Node::Pipe { left, right } if is_env_var_at(ast, *left, depth, slot) => {
            match &ast.nodes[right.raw as usize] {
                Node::Call { op, arg: None } if pure_memo_bit(*op) != 0 => {
                    *mask |= pure_memo_bit(*op);
                    true
                }
                _ => false,
            }
        }
        Node::Pipe { left, right }
        | Node::Comma { left, right }
        | Node::Binary { left, right, .. }
        | Node::DynIndex {
            target: left,
            key: right,
            ..
        } => {
            scan_var_ops(ast, *left, depth, slot, r, mask)
                && scan_var_ops(ast, *right, depth, slot, r, mask)
        }
        Node::Negate(operand) => scan_var_ops(ast, *operand, depth, slot, r, mask),
        Node::Array(body) => match *body {
            Some(b) => scan_var_ops(ast, b, depth, slot, r, mask),
            None => true,
        },
        Node::Object(entries) => {
            for e in entries.iter() {
                if let Key::Expr(node) = &e.key
                    && !scan_var_ops(ast, *node, depth, slot, r, mask)
                {
                    return false;
                }
                if !scan_var_ops(ast, e.value, depth, slot, r, mask) {
                    return false;
                }
            }
            true
        }
        Node::If { cond, then, els } => {
            scan_var_ops(ast, *cond, depth, slot, r, mask)
                && scan_var_ops(ast, *then, depth, slot, r, mask)
                && scan_var_ops(ast, *els, depth, slot, r, mask)
        }
        Node::Try { body, handler } => {
            scan_var_ops(ast, *body, depth, slot, r, mask)
                && (match *handler {
                    Some(h) => scan_var_ops(ast, h, depth, slot, r, mask),
                    None => true,
                })
        }
        Node::Call { op, arg } if !matches!(*op, Builtin::Path | Builtin::Pick) => match *arg {
            Some(a) => scan_var_ops(ast, a, depth, slot, r, mask),
            None => true,
        },
        Node::Call2 { a, b, .. } => {
            scan_var_ops(ast, *a, depth, slot, r, mask)
                && scan_var_ops(ast, *b, depth, slot, r, mask)
        }
        Node::CallUser { holder, args, .. } => *holder > depth && args.is_empty(),
        Node::Bind {
            expr,
            pattern: Pattern::Var(_),
            body,
        } => {
            scan_var_ops(ast, *expr, depth, slot, r, mask)
                && scan_var_ops(ast, *body, depth + 1, slot, r, mask)
        }
        Node::Reduce {
            expr,
            pattern: Pattern::Var(_),
            init,
            update,
        } => {
            scan_var_ops(ast, *expr, depth, slot, r, mask)
                && scan_var_ops(ast, *init, depth, slot, r, mask)
                && scan_var_ops(ast, *update, depth + 1, slot, r, mask)
        }
        Node::Foreach {
            expr,
            pattern: Pattern::Var(_),
            init,
            update,
            extract,
        } => {
            scan_var_ops(ast, *expr, depth, slot, r, mask)
                && scan_var_ops(ast, *init, depth, slot, r, mask)
                && scan_var_ops(ast, *update, depth + 1, slot, r, mask)
                && (match *extract {
                    Some(ex) => scan_var_ops(ast, ex, depth + 1, slot, r, mask),
                    None => true,
                })
        }
        _ => false,
    }
}

/// Builds a `. as $r | body` frame without cloning `v` when `$r` is unused or only read via pure scalar builtins.
pub(crate) fn bind_id_vars(ast: &mut Ast, slot: u64, body: NodeId, v: &Value) -> Vec<Value> {
    let mut mask: u64 = 0;
    if scan_var_ops(ast, body, 0, slot, 0, &mut mask) {
        let mark: u64 = ast.bind_memo.len() as u64;
        let fr: u64 = ast.frames.len() as u64;
        let ok: bool = mask == 0
            || (match 'try_9: {
                if (mask & 1) != 0
                    && let PureVal::Emit(value) = match pure_var_builtin(Builtin::Length, v) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }
                {
                    ast.bind_memo.push_grown(BindMemo {
                        frame: fr,
                        op: Builtin::Length,
                        value,
                    });
                }
                if (mask & 2) != 0
                    && let PureVal::Emit(value) = match pure_var_builtin(Builtin::Utf8bytelength, v)
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }
                {
                    ast.bind_memo.push_grown(BindMemo {
                        frame: fr,
                        op: Builtin::Utf8bytelength,
                        value,
                    });
                }
                if (mask & 4) != 0
                    && let PureVal::Emit(value) = match pure_var_builtin(Builtin::Type, v) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    }
                {
                    ast.bind_memo.push_grown(BindMemo {
                        frame: fr,
                        op: Builtin::Type,
                        value,
                    });
                }
                Ok(true)
            } {
                Ok(v) => v,
                Err(Fault { .. }) => false,
            });
        if ok {
            return single_var_frame_owned(slot, Value::Null);
        }
        ast.bind_memo.truncate(mark as usize);
    }
    single_var_frame_owned(slot, clone_value(v))
}

/// Walks borrowed `.` / `.k` / `.[i]` projections (and one trailing pure zero-arg builtin)
/// over reverse-order pipe `steps` (`pair_end` when empty) or forward `conts` (when `use_conts`).
pub(crate) fn walk_var_chain(
    ast: &Ast,
    steps: &[NodeId],
    pair_end: NodeId,
    conts: &[Cont],
    use_conts: bool,
    pos: u64,
    depth: u64,
    v: &Value,
) -> Result<(u64, Option<Value>), Fault> {
    let has_next: bool = if use_conts {
        pos < conts.len() as u64 && matches!(conts[pos as usize].kind, ContKind::Step)
    } else {
        pos > 0
    };
    if !has_next || depth >= MAX_BORROW_PIPE_DEPTH {
        return Ok((pos, Some(clone_value(v))));
    }
    let next_id: NodeId = if use_conts {
        conts[pos as usize].id
    } else if !steps.is_empty() {
        steps[(pos - 1) as usize]
    } else {
        pair_end
    };
    let next_pos: u64 = if use_conts { pos + 1 } else { pos - 1 };
    match &ast.nodes[next_id.raw as usize] {
        Node::Identity => walk_var_chain(
            ast,
            steps,
            pair_end,
            conts,
            use_conts,
            next_pos,
            depth + 1,
            v,
        ),
        Node::Field { name, optional } => match v {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => walk_var_chain(
                    ast,
                    steps,
                    pair_end,
                    conts,
                    use_conts,
                    next_pos,
                    depth + 1,
                    &obj.values[i as usize],
                ),
                None => walk_var_chain(
                    ast,
                    steps,
                    pair_end,
                    conts,
                    use_conts,
                    next_pos,
                    depth + 1,
                    &Value::Null,
                ),
            },
            Value::Null => walk_var_chain(
                ast,
                steps,
                pair_end,
                conts,
                use_conts,
                next_pos,
                depth + 1,
                &Value::Null,
            ),
            _ => {
                if !*optional {
                    fail_field(v, name)?;
                }
                Ok((pos, None))
            }
        },
        Node::Index { index, optional } => match v {
            Value::List(items) => match resolve_index(items.len() as u64, *index) {
                Some(i) => walk_var_chain(
                    ast,
                    steps,
                    pair_end,
                    conts,
                    use_conts,
                    next_pos,
                    depth + 1,
                    &items[i as usize],
                ),
                None => walk_var_chain(
                    ast,
                    steps,
                    pair_end,
                    conts,
                    use_conts,
                    next_pos,
                    depth + 1,
                    &Value::Null,
                ),
            },
            Value::Null => walk_var_chain(
                ast,
                steps,
                pair_end,
                conts,
                use_conts,
                next_pos,
                depth + 1,
                &Value::Null,
            ),
            _ => {
                if !*optional {
                    fail_index_i64(v, *index)?;
                }
                Ok((pos, None))
            }
        },
        Node::Call { op, arg: None } => match pure_var_builtin(*op, v)? {
            PureVal::Emit(value) => Ok((next_pos, Some(value))),
            PureVal::Empty => Ok((pos, None)),
            PureVal::Unhandled => Ok((pos, Some(clone_value(v)))),
        },
        _ => Ok((pos, Some(clone_value(v)))),
    }
}

pub(crate) fn eval_var_chain(
    ast: &Ast,
    id: NodeId,
    steps: &[NodeId],
    pair_end: NodeId,
    conts: &[Cont],
    use_conts: bool,
    pos: u64,
    depth: u64,
) -> Result<(u64, Option<Value>), Fault> {
    match &ast.nodes[id.raw as usize] {
        Node::Var(index) => walk_var_chain(
            ast,
            steps,
            pair_end,
            conts,
            use_conts,
            pos,
            depth,
            &ast.vars[*index as usize].value,
        ),
        Node::EnvVar { levels, slot } => {
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            if !ast.bind_memo.is_empty()
                && (if use_conts {
                    pos < conts.len() as u64 && matches!(conts[pos as usize].kind, ContKind::Step)
                } else {
                    pos > 0
                })
            {
                let next_id: NodeId = if use_conts {
                    conts[pos as usize].id
                } else if !steps.is_empty() {
                    steps[(pos - 1) as usize]
                } else {
                    pair_end
                };
                if let Some(val) = bind_memo_hit(ast, fr, next_id) {
                    return Ok((if use_conts { pos + 1 } else { pos - 1 }, Some(val)));
                }
            }
            walk_var_chain(
                ast,
                steps,
                pair_end,
                conts,
                use_conts,
                pos,
                depth,
                &ast.frames[fr as usize].vars[*slot as usize],
            )
        }
        _ => Err(runtime("internal: expected variable node")),
    }
}

pub(crate) fn eval_var_pipe(
    ast: &Ast,
    id: NodeId,
    steps: &[NodeId],
    pair_end: NodeId,
    rem: u64,
    depth: u64,
) -> Result<(u64, Option<Value>), Fault> {
    eval_var_chain(ast, id, steps, pair_end, &no_conts(), false, rem, depth)
}

pub(crate) fn eval_var_conts(
    ast: &Ast,
    id: NodeId,
    conts: &[Cont],
    at: u64,
    depth: u64,
) -> Result<(u64, Option<Value>), Fault> {
    let empty: Vec<NodeId> = Vec::new();
    eval_var_chain(ast, id, &empty, NodeId { raw: 0 }, conts, true, at, depth)
}

pub(crate) fn single_var_frame_owned(slot: u64, v: Value) -> Vec<Value> {
    let mut vars: Vec<Value> = Vec::with_capacity((slot + 1) as usize);
    while (vars.len() as u64) < slot {
        vars.push_grown(Value::Null);
    }
    vars.push_grown(v);
    vars
}

pub(crate) fn single_var_frame(slot: u64, v: &Value) -> Vec<Value> {
    single_var_frame_owned(slot, clone_value(v))
}

pub(crate) fn eval_pipe_slice_inner(
    ast: &mut Ast,
    steps: &[NodeId],
    pair_first: NodeId,
    pair_end: NodeId,
    at: u64,
    depth: u64,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut cur_at: u64 = at;
    loop {
        if cur_at == 0 {
            eval_into(ast, pipe_last(steps, pair_end), input, out)?;
            return Ok(());
        }
        let step: NodeId = if !steps.is_empty() {
            steps[cur_at as usize]
        } else {
            pair_first
        };
        let next_step: NodeId = if !steps.is_empty() {
            steps[(cur_at - 1) as usize]
        } else {
            pair_end
        };
        // SAFETY: nothing here changes `nodes`.
        match unsafe { rt::held(&ast.nodes[step.raw as usize]) } {
            Node::Identity => {
                cur_at = cur_at - 1;
            }
            Node::Call { op, arg } => match *arg {
                None => match *op {
                    Builtin::Empty => return Ok(()),
                    Builtin::Values => {
                        if matches!(input, Value::Null) {
                            return Ok(());
                        }
                        cur_at -= 1;
                    }
                    _ => {
                        let mut current: Vec<Value> = Vec::new();
                        run_plain(ast, *op, input, &mut current)?;
                        eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                        return Ok(());
                    }
                },
                Some(arg_id) => {
                    if matches!(*op, Builtin::Select) {
                        let hits: u64 = eval_truthy_count(ast, arg_id, input)?;
                        if hits == 0 {
                            return Ok(());
                        }
                        if hits == 1 {
                            cur_at -= 1;
                        } else {
                            for _ in 0..hits {
                                eval_pipe_next(ast, steps, pair_end, cur_at, depth, input, out)?;
                            }
                            return Ok(());
                        }
                    } else if !ast.effects
                        && matches!(*op, Builtin::Map)
                        && is_length_call(ast, next_step)
                    {
                        let total: u64 = count_map(ast, arg_id, input)?;
                        emit_fused_count(ast, steps, cur_at, total, out)?;
                        return Ok(());
                    } else {
                        let mut current: Vec<Value> = Vec::new();
                        eval_into(ast, step, input, &mut current)?;
                        eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                        return Ok(());
                    }
                }
            },
            Node::Array(body) => {
                if !ast.effects && is_length_call(ast, next_step) {
                    let total: u64 = match *body {
                        Some(b) => eval_count(ast, b, input)?,
                        None => 0,
                    };
                    emit_fused_count(ast, steps, cur_at, total, out)?;
                    return Ok(());
                }
                if !ast.effects && is_add_call(ast, next_step) {
                    let summed = eval_array_add(ast, *body, input)?;
                    emit_fused_value(ast, steps, cur_at, summed, out)?;
                    return Ok(());
                }
                let mut current: Vec<Value> = Vec::new();
                eval_array_into(ast, *body, input, &mut current)?;
                eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                return Ok(());
            }
            Node::Iterate(optional) => {
                if depth < MAX_BORROW_PIPE_DEPTH {
                    match input {
                        Value::List(items) => {
                            for i in 0..items.len() as u64 {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &items[i as usize],
                                    out,
                                )?;
                            }
                        }
                        Value::Object(JsonObj { values, .. }) => {
                            for i in 0..values.len() as u64 {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &values[i as usize],
                                    out,
                                )?;
                            }
                        }
                        _ => {
                            if !*optional {
                                fail_iterate(input)?;
                            }
                        }
                    }
                    return Ok(());
                }
                let mut current: Vec<Value> = Vec::new();
                iterate_into(input, *optional, 0, &mut current)?;
                eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                return Ok(());
            }
            Node::Field { name, optional } => {
                if depth < MAX_BORROW_PIPE_DEPTH {
                    match input {
                        Value::Object(obj) => match json_obj_find_idx(obj, name) {
                            Some(i) => {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &obj.values[i as usize],
                                    out,
                                )?;
                            }
                            None => {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &Value::Null,
                                    out,
                                )?;
                            }
                        },
                        Value::Null => {
                            eval_pipe_next(ast, steps, pair_end, cur_at, depth, &Value::Null, out)?;
                        }
                        _ => {
                            if !*optional {
                                fail_field(input, name)?;
                            }
                        }
                    }
                    return Ok(());
                }
                let mut current: Vec<Value> = Vec::new();
                field_into(input, name, *optional, &mut current)?;
                eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                return Ok(());
            }
            Node::Index { index, optional } => {
                if depth < MAX_BORROW_PIPE_DEPTH {
                    match input {
                        Value::List(items) => match resolve_index(items.len() as u64, *index) {
                            Some(i) => {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &items[i as usize],
                                    out,
                                )?;
                            }
                            None => {
                                eval_pipe_next(
                                    ast,
                                    steps,
                                    pair_end,
                                    cur_at,
                                    depth,
                                    &Value::Null,
                                    out,
                                )?;
                            }
                        },
                        Value::Null => {
                            eval_pipe_next(ast, steps, pair_end, cur_at, depth, &Value::Null, out)?;
                        }
                        _ => {
                            if !*optional {
                                fail_index_i64(input, *index)?;
                            }
                        }
                    }
                    return Ok(());
                }
                let mut current: Vec<Value> = Vec::new();
                index_into(input, *index, *optional, &mut current)?;
                eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                return Ok(());
            }
            Node::Var(..) | Node::EnvVar { .. } => {
                let (rem, got) = eval_var_pipe(ast, step, steps, pair_end, cur_at, depth)?;
                let Some(val) = got else {
                    return Ok(());
                };
                if rem == 0 {
                    out.push_grown(val);
                } else if rem == 1 {
                    eval_owned_into(ast, pipe_last(steps, pair_end), val, out)?;
                } else {
                    eval_pipe_tail(ast, steps, rem - 1, vec![val], out)?;
                }
                return Ok(());
            }
            _ => {
                let mut current: Vec<Value> = Vec::new();
                eval_into(ast, step, input, &mut current)?;
                eval_pipe_tail_or_last(ast, steps, pair_end, cur_at - 1, current, out)?;
                return Ok(());
            }
        }
    }
}

pub(crate) fn eval_array_into(
    ast: &mut Ast,
    body: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match body {
        Some(value) => {
            let mut items: Vec<Value> = Vec::new();
            eval_into(ast, value, input, &mut items)?;
            out.push_grown(guard_container_depth(ast, Value::List(items), 1)?);
            Ok(())
        }
        None => {
            out.push_grown(Value::List(Vec::new()));
            Ok(())
        }
    }
}

/// Iterative preorder recursive descent (`..`), matching jq 1.7 without stack recursion.
pub(crate) fn eval_recurse_into(input: &Value, out: &mut Vec<Value>) {
    let mut stack: Vec<Value> = vec![clone_value(input)];
    while !stack.is_empty() {
        let cur: Value = stack.pop().expect("pop of an empty buffer");
        match &cur {
            Value::List(items) => {
                let mut i: u64 = items.len() as u64;
                while i > 0 {
                    i -= 1;
                    stack.push_grown(clone_value(&items[i as usize]));
                }
            }
            Value::Object(JsonObj { values, .. }) => {
                let mut i: u64 = values.len() as u64;
                while i > 0 {
                    i -= 1;
                    stack.push_grown(clone_value(&values[i as usize]));
                }
            }
            _ => {}
        }
        out.push_grown(cur);
    }
}

/// Evaluates a left-nested comma chain iteratively in O(1) call stack without cloning `input`.
pub(crate) fn comma_parts(ast: &Ast, start: NodeId) -> Vec<NodeId> {
    let mut parts: Vec<NodeId> = Vec::new();
    let mut cur: NodeId = start;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Comma { left, right } => {
                parts.push_grown(*right);
                cur = *left;
            }
            _ => {
                parts.push_grown(cur);
                break;
            }
        }
    }
    parts
}

pub(crate) fn eval_comma_into(
    ast: &mut Ast,
    start: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let parts = comma_parts(ast, start);
    let mut i: u64 = parts.len() as u64;
    while i > 0 {
        i = i - 1;
        eval_into(ast, parts[i as usize], input, out)?;
    }
    Ok(())
}

/// Result of [[eval_one_fast]]: either a finished single-value answer or the remaining node (after
/// stepping through `if` / `. | right`) to hand straight to [[eval_into_general]] without
/// re-evaluating earlier conditions.
#[derive(Debug)]
pub(crate) enum OneStep {
    Emit(Value),
    Empty,
    General(NodeId),
}

#[inline]
pub(crate) fn one_step_of(v: Option<Value>) -> OneStep {
    match v {
        Some(x) => OneStep::Emit(x),
        None => OneStep::Empty,
    }
}

/// Evaluates a `Flow.Single` `target[key]` (key before target, matching jq) while borrowing
/// `target` (and `key` when it is also a pure atom).
pub(crate) fn dyn_index_atom_target(
    ast: &Ast,
    target: NodeId,
    kv: &Value,
    optional: bool,
    input: &Value,
) -> Result<Option<Value>, Fault> {
    Ok(
        with_borrowed_atom(ast, target, input, |base| -> Result<_, Fault> {
            Ok(dyn_index_one(base, kv, optional)?)
        })
        .map_err(|e| match e {
            rt::OneOf2::A(e) => e,
            rt::OneOf2::B(e) => e,
        })?,
    )
}

pub(crate) fn eval_dyn_index_one(
    ast: &mut Ast,
    target: NodeId,
    key: NodeId,
    optional: bool,
    input: &Value,
) -> Result<Option<Value>, Fault> {
    if lhs_atom_frame_pure(ast, key) {
        return Ok(
            with_borrowed_atom(ast, key, input, |kv| -> Result<_, Fault> {
                Ok(dyn_index_atom_target(ast, target, kv, optional, input)?)
            })
            .map_err(|e| match e {
                rt::OneOf2::A(e) => e,
                rt::OneOf2::B(e) => e,
            })?,
        );
    }
    let Some(kv) = eval_one(ast, key, input)? else {
        return Ok(None);
    };
    let mut kv_scope = Scoped::new(kv, drop_value_iter);
    let kv = &mut *kv_scope;
    dyn_index_atom_target(ast, target, kv, optional, input)
}

pub(crate) fn apply_dyn_slice_val(
    base: &Value,
    sv: &Value,
    ev: &Value,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    if matches!(sv, Value::Null | Value::Number(_))
        && matches!(ev, Value::Null | Value::Number(_))
        && matches!(base, Value::Str(_) | Value::List(_) | Value::Null)
    {
        let fb = slice_bound_step(sv)?;
        let tb = slice_bound_step(ev)?;
        return slice_one_raw(base, fb, tb, &None, optional);
    }
    let Projection::At { step, .. } = slice_projection(clone_value(sv), clone_value(ev), optional)
    else {
        return Ok(None);
    };
    read_child_borrowed(base, &step, optional)
}

/// Evaluates a `Flow.Single` `target[from:to]` (`from`, then `to`, then `target`, matching jq)
/// directly on the borrowed `target` without building a `{start, end}` object on valid slices.
pub(crate) fn eval_dyn_slice_one(
    ast: &mut Ast,
    target: NodeId,
    from: Option<NodeId>,
    to: Option<NodeId>,
    optional: bool,
    input: &Value,
) -> Result<Option<Value>, Fault> {
    let sv: Value = match from {
        Some(f) => match eval_one(ast, f, input)? {
            Some(v) => v,
            None => return Ok(None),
        },
        None => Value::Null,
    };
    let mut sv_scope = Scoped::new(sv, drop_value_iter);
    let sv = &mut *sv_scope;
    let ev: Value = match to {
        Some(t) => match eval_one(ast, t, input)? {
            Some(v) => v,
            None => return Ok(None),
        },
        None => Value::Null,
    };
    let mut ev_scope = Scoped::new(ev, drop_value_iter);
    let ev = &mut *ev_scope;
    Ok(
        with_borrowed_atom(ast, target, input, |base| -> Result<_, Fault> {
            Ok(apply_dyn_slice_val(base, sv, ev, optional)?)
        })
        .map_err(|e| match e {
            rt::OneOf2::A(e) => e,
            rt::OneOf2::B(e) => e,
        })?,
    )
}

pub(crate) fn eval_try_one(
    ast: &mut Ast,
    body: NodeId,
    handler: Option<NodeId>,
    input: &Value,
) -> Result<Option<Value>, Fault> {
    let caught: Option<Str> = match 'try_20: {
        return Ok(match eval_one(ast, body, input) {
            Ok(v) => v,
            Err(e) => break 'try_20 Err(e),
        });
    } {
        Ok(v) => v,
        Err(Fault {
            kind: FaultKind::Runtime,
            msg,
            ..
        }) => Some(msg.clone()),
        Err(other) => return Err(other),
    };
    let Some(err_msg) = caught else {
        return Ok(None);
    };
    let Some(h) = handler else {
        drop_opt_value_iter(take_error_value(ast));
        return Ok(None);
    };
    let arg = take_caught_arg(ast, err_msg);
    if matches!(ast.nodes[h.raw as usize], Node::Identity) {
        return Ok(Some(arg));
    }
    let mut arg_scope = Scoped::new(arg, drop_value_iter);
    let arg = &mut *arg_scope;
    eval_one(ast, h, arg)
}

/// Single owner for buffer-free `Flow.Single` evaluation, shared by [[eval_one]],
/// [[eval_single_scratch]], and [[eval_into]]. Caller guarantees `ast.flow[start.raw] is .Single`.
pub(crate) fn eval_one_fast(ast: &mut Ast, start: NodeId, input: &Value) -> Result<OneStep, Fault> {
    let mut id = start;
    loop {
        match ast.nodes[id.raw as usize] {
            Node::Identity => return Ok(OneStep::Emit(clone_value(input))),
            Node::Literal(ref value) => return Ok(OneStep::Emit(clone_value(value))),
            Node::Var(index) => {
                return Ok(OneStep::Emit(clone_value(&ast.vars[index as usize].value)));
            }
            Node::EnvVar { levels, slot } => {
                let fr = frame_at(ast, levels);
                if slot >= ast.frames[fr as usize].vars.len() as u64 {
                    return Err(runtime("internal: unbound variable"));
                }
                return Ok(OneStep::Emit(clone_value(
                    &ast.frames[fr as usize].vars[slot as usize],
                )));
            }
            Node::Field { ref name, optional } => {
                return Ok(one_step_of(field_one(input, name, optional)?));
            }
            Node::Index { index, optional } => {
                return Ok(one_step_of(index_one(input, index, optional)?));
            }
            Node::Slice { from, to, optional } => {
                return Ok(one_step_of(slice_one_raw(
                    input, from, to, &None, optional,
                )?));
            }
            Node::Negate(operand) => {
                if matches!(ast.nodes[operand.raw as usize], Node::Identity) {
                    return Ok(OneStep::Emit(negate(input)?));
                }
                let Some(v) = eval_one(ast, operand, input)? else {
                    return Ok(OneStep::Empty);
                };
                let mut v_scope = Scoped::new(v, drop_value_iter);
                let v = &mut *v_scope;
                return Ok(OneStep::Emit(negate(v)?));
            }
            Node::Binary { op, left, right } => {
                if let Node::Binary { left: ll, .. } = &ast.nodes[left.raw as usize]
                    && matches!(ast.nodes[ll.raw as usize], Node::Binary { .. })
                {
                    return Ok(OneStep::General(id));
                }
                return Ok(one_step_of(eval_binary_node_one(
                    ast, id, op, left, right, input,
                )?));
            }
            Node::If { cond, then, els } => {
                let Some(cv) = eval_one(ast, cond, input)? else {
                    return Ok(OneStep::Empty);
                };
                let ok = truthy(&cv);
                drop_value_iter(cv);
                id = if ok { then } else { els };
            }
            Node::CallUser { func, holder, .. } => {
                return Ok(one_step_of(eval_user_call_one(
                    ast, id, func, holder, input,
                )?));
            }
            Node::Call {
                op: Builtin::Error,
                arg: None,
            } => return Err(raise_error_value(ast, clone_value(input))),
            Node::Call { op, arg: None }
                if matches!(
                    op,
                    Builtin::Length
                        | Builtin::Utf8bytelength
                        | Builtin::Type
                        | Builtin::Empty
                        | Builtin::Not
                        | Builtin::Tostring
                        | Builtin::Tojson
                ) =>
            {
                return Ok(match pure_var_builtin(op, input)? {
                    PureVal::Emit(value) => OneStep::Emit(value),
                    PureVal::Empty => OneStep::Empty,
                    PureVal::Unhandled => OneStep::General(id),
                });
            }
            Node::Try { body, handler } => {
                return Ok(one_step_of(eval_try_one(ast, body, handler, input)?));
            }
            Node::DynIndex {
                target,
                key,
                optional,
            } if lhs_atom_frame_pure(ast, target) => {
                return Ok(one_step_of(eval_dyn_index_one(
                    ast, target, key, optional, input,
                )?));
            }
            Node::DynSlice {
                target,
                from,
                to,
                optional,
            } if lhs_atom_frame_pure(ast, target) => {
                return Ok(one_step_of(eval_dyn_slice_one(
                    ast, target, from, to, optional, input,
                )?));
            }
            Node::Pipe { left, right }
                if !ast.effects
                    && !matches!(ast.nodes[left.raw as usize], Node::Pipe { .. })
                    && !matches!(ast.nodes[right.raw as usize], Node::Pipe { .. }) =>
            {
                // SAFETY: nothing here changes `nodes`.
                match unsafe { rt::held(&ast.nodes[left.raw as usize]) } {
                    Node::Identity => {
                        id = right;
                    }
                    Node::Field { name, optional } => {
                        return Ok(match input {
                            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                                Some(i) => {
                                    one_step_of(eval_one(ast, right, &obj.values[i as usize])?)
                                }
                                None => one_step_of(eval_one(ast, right, &Value::Null)?),
                            },
                            Value::Null => one_step_of(eval_one(ast, right, &Value::Null)?),
                            _ => {
                                if !*optional {
                                    fail_field(input, name)?;
                                }
                                OneStep::Empty
                            }
                        });
                    }
                    Node::Index { index, optional } => {
                        return Ok(match input {
                            Value::List(items) => match resolve_index(items.len() as u64, *index) {
                                Some(i) => one_step_of(eval_one(ast, right, &items[i as usize])?),
                                None => one_step_of(eval_one(ast, right, &Value::Null)?),
                            },
                            Value::Null => one_step_of(eval_one(ast, right, &Value::Null)?),
                            _ => {
                                if !*optional {
                                    fail_index_i64(input, *index)?;
                                }
                                OneStep::Empty
                            }
                        });
                    }
                    Node::Array(body) if is_length_call(ast, right) => {
                        let n = match *body {
                            Some(b) => eval_count(ast, b, input)?,
                            None => 0,
                        };
                        return Ok(OneStep::Emit(Value::Number(Number { text: u64_text(n) })));
                    }
                    _ => return Ok(OneStep::General(id)),
                }
            }
            _ => return Ok(OneStep::General(id)),
        }
    }
}

/// Evaluates a `Flow.Single` node against a borrowed `input`, allocating a temporary buffer only
/// when [[eval_one_fast]] returns `.General`.
pub(crate) fn eval_one(ast: &mut Ast, id: NodeId, input: &Value) -> Result<Option<Value>, Fault> {
    match eval_one_fast(ast, id, input)? {
        OneStep::Emit(v) => Ok(Some(v)),
        OneStep::Empty => Ok(None),
        OneStep::General(rem) => {
            let mut tmp = Vec::new();
            let end_22__ = 'defer_22: {
                match eval_into_general(ast, rem, input, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_22 Err(e),
                };
                if tmp.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(tmp.pop().expect("pop of an empty buffer")))
                }
            };
            drain_buf_iter(&mut tmp);
            end_22__
        }
    }
}

/// Evaluates `if`/`elif`/`else` chains iteratively in O(1) call stack without cloning `input`
/// or allocating per-branch condition buffers (a non-`Product` `If` has a `Flow.Single` cond).
pub(crate) fn eval_if_into(
    ast: &mut Ast,
    start: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut cur = start;
    loop {
        match ast.nodes[cur.raw as usize] {
            Node::If { cond, then, els }
                if !matches!(ast.flow[cur.raw as usize], Flow::Product) =>
            {
                let Some(cv) = eval_one(ast, cond, input)? else {
                    return Ok(());
                };
                let ok = truthy(&cv);
                drop_value_iter(cv);
                cur = if ok { then } else { els };
            }
            _ => {
                eval_into(ast, cur, input, out)?;
                return Ok(());
            }
        }
    }
}

/// Evaluates `id` against a borrowed `input`, pushing every produced value onto `out` in order.
/// This is the plain evaluator: it has no stopping rule and no shared state, so every buffer it
/// fills (`[...]`, `{...}`, `reduce`, call arguments) is always complete. Early stopping lives
/// only in [[eval_limited]], which asks for at most as many values as its own sink still wants.
pub(crate) fn eval_into(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match ast.flow[id.raw as usize] {
        Flow::Product => eval_limited_buf(ast, id, input, None, out),
        Flow::Single => match eval_one_fast(ast, id, input)? {
            OneStep::Emit(v) => {
                out.push_grown(v);
                Ok(())
            }
            OneStep::Empty => Ok(()),
            OneStep::General(rem) => eval_into_general(ast, rem, input, out),
        },
        Flow::Generator => eval_into_general(ast, id, input, out),
    }
}

/// Evaluates `Flow.Generator` nodes and `Flow.Single` nodes returned as `.General` by
/// [[eval_one_fast]].
pub(crate) fn eval_into_general(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[id.raw as usize]) } {
        Node::Identity
        | Node::Field { .. }
        | Node::Index { .. }
        | Node::Slice { .. }
        | Node::Literal(_)
        | Node::Var(_)
        | Node::EnvVar { .. }
        | Node::Negate(_) => Err(runtime("internal: scalar node in eval_into_general")),
        Node::Recurse => {
            eval_recurse_into(input, out);
            Ok(())
        }
        Node::DynIndex {
            target,
            key,
            optional,
        } if matches!(ast.nodes[target.raw as usize], Node::EnvVar { .. }) => {
            let Node::EnvVar {
                levels: tl,
                slot: ts,
            } = ast.nodes[target.raw as usize]
            else {
                return Err(runtime("internal: unreachable non-EnvVar"));
            };
            let tfr = frame_at(ast, tl);
            let mut keys = Vec::new();
            let end_24__ = {
                let mut held = eval_held(ast, *key, input, &mut keys);
                let end_25__ = 'defer_25: {
                    if ts >= ast.frames[tfr as usize].vars.len() as u64 {
                        break 'defer_25 Err(runtime("internal: unbound variable"));
                    }
                    for ki in 0..keys.len() as u64 {
                        match dyn_index_into(
                            &ast.frames[tfr as usize].vars[ts as usize],
                            &keys[ki as usize],
                            *optional,
                            out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_25 Err(e),
                        };
                    }
                    raise_held(ast, &mut held)
                };
                drop_held_fault(&mut held);
                end_25__
            };
            drain_buf_iter(&mut keys);
            end_24__
        }
        Node::DynIndex { .. } | Node::DynSlice { .. } => dynamic_into(ast, id, input, out),
        Node::Iterate(optional) => iterate_into(input, *optional, 0, out),
        Node::Pipe { left, right } => {
            if ast.effects || multiple(&ast.flow, id) {
                eval_limited_buf(ast, id, input, None, out)?;
                return Ok(());
            }
            if !matches!(ast.nodes[left.raw as usize], Node::Pipe { .. })
                && !matches!(ast.nodes[right.raw as usize], Node::Pipe { .. })
            {
                eval_pipe_pair(ast, *left, *right, input, out)?;
                return Ok(());
            }
            let steps: Vec<NodeId> = flatten_pipe(ast, id);
            if steps.is_empty() {
                out.push_grown(clone_value(input));
                return Ok(());
            }
            eval_pipe_slice(ast, &steps, steps.len() as u64 - 1, 0, input, out)
        }
        Node::Comma { left, right } => {
            if matches!(ast.nodes[left.raw as usize], Node::Comma { .. }) {
                eval_comma_into(ast, id, input, out)?;
                return Ok(());
            }
            eval_into(ast, *left, input, out)?;
            eval_into(ast, *right, input, out)
        }
        Node::FreshLabel => {
            let label = object_of(
                vec![Str::lit("__jq")],
                vec![number_of(ast.label_seq as f64)],
            );
            ast.label_seq += 1;
            out.push_grown(label);
            Ok(())
        }
        Node::CallUser { func, holder, .. } => eval_user_call(ast, id, *func, *holder, input, out),
        Node::CallParam { holder, slot, .. } => eval_call_param(ast, *holder, *slot, input, out),
        Node::Bind { .. } | Node::Foreach { .. } | Node::Regex(_) => {
            eval_limited_buf(ast, id, input, None, out)
        }
        Node::Reduce { .. } => eval_reduce_into(ast, id, input, out),
        Node::Assign { path, op, rhs } => eval_assign_into(ast, *path, *op, *rhs, input, out),
        Node::Del(path) => eval_del_into(ast, *path, input, out),
        Node::Try { body, handler } => {
            let caught: Option<Str> = match 'try_27: {
                match eval_into(ast, *body, input, out) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(Fault {
                    kind: FaultKind::Runtime,
                    msg,
                    ..
                }) => Some(msg.clone()),
                Err(other) => return Err(other),
            };
            if let Some(err_msg) = caught {
                if let Some(h) = *handler {
                    let arg = take_caught_arg(ast, err_msg);
                    let mut arg_scope = Scoped::new(arg, drop_value_iter);
                    let arg = &mut *arg_scope;
                    eval_into(ast, h, arg, out)?;
                } else {
                    drop_opt_value_iter(take_error_value(ast));
                }
            };
            Ok(())
        }
        Node::Array(body) => eval_array_into(ast, *body, input, out),
        Node::Object(entries) => object_into(ast, entries, input, out),
        Node::Call { op, arg } => builtin_into(ast, *op, *arg, input, out),
        Node::Call2 { op, a, b } => builtin2_into(ast, *op, *a, *b, input, out),
        Node::Call3 { op, a, b, c } => builtin3_into(ast, *op, *a, *b, *c, input, out),
        Node::Call4 { op, a, b, c, d } => builtin4_into(ast, *op, *a, *b, *c, *d, input, out),
        Node::Binary { left, right, .. } => {
            if let Node::Binary { left: ll, .. } = ast.nodes[left.raw as usize]
                && matches!(ast.nodes[ll.raw as usize], Node::Binary { .. })
            {
                eval_binary_into(ast, id, input, out)?;
                return Ok(());
            }
            eval_alt_gen_into(ast, *left, *right, input, out)
        }
        Node::If { .. } => eval_if_into(ast, id, input, out),
    }
}
