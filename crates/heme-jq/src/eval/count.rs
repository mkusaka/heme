//! `apps/bjq/eval/count.blood`.
use crate::*;

/// Count at the same sink boundary as a normal run. A discarded
/// generator still gets to produce effects and fail in its normal order.
pub(crate) fn count_stream_depth(
    ast: &mut Ast,
    first: NodeId,
    input: &Value,
    rest: &Vec<Cont>,
    mode: SinkMode,
    track_depth: bool,
) -> Result<(u64, u64), Fault> {
    let mut sink = sink_buf(Vec::new());
    sink.mode = mode;
    sink.track_count_depth = track_depth;
    {
        let _layer_1 = DiscardStdio::provide();

        eval_stage_limited(ast, first, rest, 0, input, None, &mut sink)?;
    }
    let max_d = if sink.count == 0 {
        0u64
    } else if track_depth {
        sink.max_count_depth
    } else {
        FAST_WALK_DEPTH - 1
    };
    Ok((sink.count, max_d))
}

#[inline]
pub(crate) fn ref_depth_ub(ast: &Ast, v: &Value) -> Result<u64, Fault> {
    if ast.max_depth_ub <= FAST_WALK_DEPTH || !has_depth_at_least(v, FAST_WALK_DEPTH) {
        return Ok(FAST_WALK_DEPTH - 1);
    }
    let (cv, d) = check_owned_depth_measured(clone_value(v), MAX_TREE_DEPTH)?;
    drop_value_iter(cv);
    Ok(d)
}

#[inline]
pub(crate) fn buf_max_depth_ub(ast: &Ast, tmp: &mut Vec<Value>) -> Result<u64, Fault> {
    if tmp.is_empty() {
        return Ok(0);
    }
    if ast.max_depth_ub <= FAST_WALK_DEPTH {
        return Ok(FAST_WALK_DEPTH - 1);
    }
    let mut max_d: u64 = FAST_WALK_DEPTH - 1;
    let mut i: u64 = 0;
    while i < tmp.len() as u64 {
        if has_depth_at_least(&tmp[i as usize], FAST_WALK_DEPTH) {
            let v = take_slot(tmp, i);
            let (cv, d) = check_owned_depth_measured(v, MAX_TREE_DEPTH)?;
            if d > max_d {
                max_d = d;
            }
            put_slot(tmp, i, cv);
        }
        i += 1;
    }
    Ok(max_d)
}

#[inline]
pub(crate) fn finish_virtual_array_depth(
    ast: &mut Ast,
    count: u64,
    max_elem_d: u64,
) -> Result<u64, Fault> {
    let arr_d = if count == 0 { 1u64 } else { max_elem_d + 1 };
    if arr_d > MAX_TREE_DEPTH {
        return Err(runtime("Path too deep"));
    }
    if arr_d >= FAST_WALK_DEPTH && arr_d > ast.max_depth_ub {
        ast.max_depth_ub = arr_d;
    }
    Ok(arr_d)
}

/// Checks `v` against `inner_wrap` elided enclosing containers (for example `1` for `[v]` or
/// `{k: v}`) eagerly, and records whether the outer virtual array (`+ 1`) would exceed
/// `MAX_TREE_DEPTH` in `depth_err` so later element errors still fire first.
pub(crate) fn check_virtual_elem_depth(
    v: Value,
    inner_wrap: u64,
    max_ub: &mut u64,
    depth_err: &mut Option<Fault>,
) -> Result<Value, Fault> {
    if matches!(v, Value::List(_) | Value::Object(_))
        && has_depth_at_least(&v, FAST_WALK_DEPTH - inner_wrap)
    {
        let (cv, d) = check_owned_depth_measured(v, MAX_TREE_DEPTH - inner_wrap)?;
        let wrapped = d + inner_wrap + 1;
        if wrapped > MAX_TREE_DEPTH {
            // `check_owned_depth_measured` adds +1 for a trailing empty `[]`/`{}` while still
            // allowing it at `limit`; re-check against the outer-array limit to match `[...]`.
            let recheck: Result<Value, Fault> = match 'try_3: {
                let (cv2, _) = match check_owned_depth_measured(cv, MAX_TREE_DEPTH - inner_wrap - 1)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(Ok(cv2))
            } {
                Ok(v) => v,
                Err(err) => Err(err.clone()),
            };
            match recheck {
                Ok(cv2) => {
                    *max_ub = MAX_TREE_DEPTH;
                    return Ok(cv2);
                }
                Err(err) => {
                    if matches!(depth_err, None) {
                        *depth_err = Some(err);
                    }
                    return Ok(Value::Null);
                }
            }
        }
        if wrapped > *max_ub {
            *max_ub = wrapped;
        }
        return Ok(cv);
    }
    Ok(v)
}

pub(crate) fn is_length_call(ast: &Ast, id: NodeId) -> bool {
    match ast.nodes[id.raw as usize] {
        Node::Call {
            op: Builtin::Length,
            arg: None,
        } => true,
        _ => false,
    }
}

/// Counts outputs of `map(arg)` on `input` without cloning mapped elements, while preserving all
/// runtime errors (type errors on `input`, any error raised by `arg` in element order, and outer `[...]` depth).
pub(crate) fn count_map(ast: &mut Ast, arg: NodeId, input: &Value) -> Result<u64, Fault> {
    match input {
        Value::List(items) => {
            let mut total: u64 = 0;
            let mut max_d: u64 = 0;
            for i in 0..items.len() as u64 {
                let (c, d) = eval_count_depth(ast, arg, &items[i as usize])?;
                total = checked_count_add(total, c)?;
                if c > 0 && d > max_d {
                    max_d = d;
                }
            }
            let _ = finish_virtual_array_depth(ast, total, max_d)?;
            Ok(total)
        }
        Value::Object(JsonObj { values, .. }) => {
            let mut total: u64 = 0;
            let mut max_d: u64 = 0;
            for i in 0..values.len() as u64 {
                let (c, d) = eval_count_depth(ast, arg, &values[i as usize])?;
                total = checked_count_add(total, c)?;
                if c > 0 && d > max_d {
                    max_d = d;
                }
            }
            let _ = finish_virtual_array_depth(ast, total, max_d)?;
            Ok(total)
        }
        _ => {
            fail_iterate(input)?;
            Ok(0)
        }
    }
}

/// Counts how many outputs of `id` on borrowed `input` are truthy (`!= false` and `!= null`), avoiding
/// allocating buffers for common predicate shapes (`.field op lit`, `not`, `and`, `or`, etc.).
pub(crate) fn eval_truthy_count(ast: &mut Ast, id: NodeId, input: &Value) -> Result<u64, Fault> {
    if ast.effects
        || (multiple(&ast.flow, id) && !matches!(ast.nodes[id.raw as usize], Node::Iterate(_)))
    {
        let (n, _) = count_stream_depth(ast, id, input, &no_conts(), SinkMode::Truthy, false)?;
        return Ok(n);
    }
    match ast.nodes[id.raw as usize] {
        Node::Identity => {
            if truthy(input) {
                Ok(1)
            } else {
                Ok(0)
            }
        }
        Node::Literal(ref value) => {
            if truthy(value) {
                Ok(1)
            } else {
                Ok(0)
            }
        }
        Node::Var(index) => {
            if truthy(&ast.vars[index as usize].value) {
                Ok(1)
            } else {
                Ok(0)
            }
        }
        Node::Field { ref name, optional } => match input {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => {
                    if truthy(&obj.values[i as usize]) {
                        Ok(1)
                    } else {
                        Ok(0)
                    }
                }
                None => Ok(0),
            },
            Value::Null => Ok(0),
            _ => {
                if optional {
                    Ok(0)
                } else {
                    fail_field(input, name)?;
                    Ok(0)
                }
            }
        },
        Node::Index { index, optional } => match input {
            Value::List(items) => match resolve_index(items.len() as u64, index) {
                Some(i) => {
                    if truthy(&items[i as usize]) {
                        Ok(1)
                    } else {
                        Ok(0)
                    }
                }
                None => Ok(0),
            },
            Value::Null => Ok(0),
            _ => {
                if optional {
                    Ok(0)
                } else {
                    fail_index_i64(input, index)?;
                    Ok(0)
                }
            }
        },
        Node::Call { op, arg } => {
            if matches!(arg, None) {
                if matches!(op, Builtin::Not) {
                    return Ok(if truthy(input) { 0 } else { 1 });
                }
                if matches!(op, Builtin::Empty) {
                    return Ok(0);
                }
            }
            let mut conds: Vec<Value> = Vec::new();
            let end_6__ = 'defer_6: {
                match eval_into(ast, id, input, &mut conds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_6 Err(e),
                };
                Ok(count_truthy_buf(&conds))
            };
            drain_buf_iter(&mut conds);
            end_6__
        }
        Node::Pipe { left, right } => {
            if let Node::Call { op, arg } = ast.nodes[right.raw as usize] {
                if matches!(arg, None) {
                    if matches!(op, Builtin::Not) {
                        let total: u64 = eval_count_unwrapped(ast, left, input)?;
                        let trues: u64 = eval_truthy_count(ast, left, input)?;
                        return Ok(total - trues);
                    }
                }
            }
            let mut conds: Vec<Value> = Vec::new();
            let end_7__ = 'defer_7: {
                match eval_into(ast, id, input, &mut conds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_7 Err(e),
                };
                Ok(count_truthy_buf(&conds))
            };
            drain_buf_iter(&mut conds);
            end_7__
        }
        Node::Binary { op, left, right } => {
            if matches!(op, BinOp::And) {
                let lt: u64 = eval_truthy_count(ast, left, input)?;
                if lt == 0 {
                    return Ok(0);
                }
                return Ok(lt * eval_truthy_count(ast, right, input)?);
            }
            if matches!(op, BinOp::Or) {
                let l_all: u64 = eval_count_unwrapped(ast, left, input)?;
                let l_true: u64 = eval_truthy_count(ast, left, input)?;
                let l_false: u64 = l_all - l_true;
                if l_false == 0 {
                    return Ok(l_true);
                }
                return Ok(l_true + l_false * eval_truthy_count(ast, right, input)?);
            }
            if is_cmp_op(op)
                && let Some(n) = try_cmp_truthy(ast, op, left, right, input)?
            {
                return Ok(n);
            }
            let mut conds: Vec<Value> = Vec::new();
            let end_8__ = 'defer_8: {
                match eval_into(ast, id, input, &mut conds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_8 Err(e),
                };
                Ok(count_truthy_buf(&conds))
            };
            drain_buf_iter(&mut conds);
            end_8__
        }
        _ => {
            let mut conds: Vec<Value> = Vec::new();
            let end_9__ = 'defer_9: {
                match eval_into(ast, id, input, &mut conds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 Err(e),
                };
                Ok(count_truthy_buf(&conds))
            };
            drain_buf_iter(&mut conds);
            end_9__
        }
    }
}

pub(crate) fn count_truthy_buf(conds: &Vec<Value>) -> u64 {
    let mut hits: u64 = 0;
    for i in 0..conds.len() as u64 {
        if truthy(&conds[i as usize]) {
            hits = hits + 1;
        }
    }
    hits
}

pub(crate) fn try_cmp_truthy(
    ast: &mut Ast,
    op: BinOp,
    left: NodeId,
    right: NodeId,
    input: &Value,
) -> Result<Option<u64>, Fault> {
    let rhs_val: &Value = match &ast.nodes[right.raw as usize] {
        Node::Literal(value) => value,
        Node::Var(index) => &ast.vars[*index as usize].value,
        _ => return Ok(None),
    };
    match &ast.nodes[left.raw as usize] {
        Node::Field { name, optional } => match input {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => {
                    let res: Value = binary(op, &obj.values[i as usize], rhs_val)?;
                    Ok(Some(if truthy(&res) { 1 } else { 0 }))
                }
                None => {
                    let res: Value = binary(op, &Value::Null, rhs_val)?;
                    Ok(Some(if truthy(&res) { 1 } else { 0 }))
                }
            },
            Value::Null => {
                let res: Value = binary(op, &Value::Null, rhs_val)?;
                Ok(Some(if truthy(&res) { 1 } else { 0 }))
            }
            _ => {
                if *optional {
                    Ok(Some(0))
                } else {
                    fail_field(input, name)?;
                    Ok(Some(0))
                }
            }
        },
        Node::Identity => {
            let res: Value = binary(op, input, rhs_val)?;
            Ok(Some(if truthy(&res) { 1 } else { 0 }))
        }
        _ => Ok(None),
    }
}

/// Counts outputs of `id` without any enclosing array wrapper (`-cs 'length'` validation, `not`/`or`).
pub(crate) fn eval_count_unwrapped(ast: &mut Ast, id: NodeId, input: &Value) -> Result<u64, Fault> {
    let (n, _) = eval_count_depth(ast, id, input)?;
    Ok(n)
}

/// Counts outputs of `id` inside `[ id ] | length`, enforcing the outer `[...]` wrapper depth
/// once `id` completes.
pub(crate) fn eval_count(ast: &mut Ast, id: NodeId, input: &Value) -> Result<u64, Fault> {
    let (n, max_d) = eval_count_depth(ast, id, input)?;
    let _ = finish_virtual_array_depth(ast, n, max_d)?;
    Ok(n)
}

/// Counts outputs of `id` on borrowed `input` and returns `(count, max_elem_depth)` (exact for deep
/// `>= FAST_WALK_DEPTH` trees whenever `ast.max_depth_ub > FAST_WALK_DEPTH`), without cloning produced
/// values and while strictly preserving every runtime error and its exact evaluation order.
pub(crate) fn eval_count_depth(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
) -> Result<(u64, u64), Fault> {
    if multiple(&ast.flow, id) && !matches!(ast.nodes[id.raw as usize], Node::Iterate(_)) {
        return count_stream_depth(ast, id, input, &no_conts(), SinkMode::Count, true);
    }
    match ast.nodes[id.raw as usize] {
        Node::Identity => Ok((1, ref_depth_ub(ast, input)?)),
        Node::Literal(ref value) => Ok((1, ref_depth_ub(ast, value)?)),
        Node::Var(index) => Ok((1, ref_depth_ub(ast, &ast.vars[index as usize].value)?)),
        Node::Field { ref name, optional } => match input {
            Value::Object(obj) => {
                let d = if ast.max_depth_ub <= FAST_WALK_DEPTH {
                    FAST_WALK_DEPTH - 1
                } else {
                    match json_obj_find_idx(obj, name) {
                        Some(i) => ref_depth_ub(ast, &obj.values[i as usize])?,
                        None => 0,
                    }
                };
                Ok((1, d))
            }
            Value::Null => Ok((1, 0)),
            _ => {
                if optional {
                    Ok((0, 0))
                } else {
                    fail_field(input, name)?;
                    Ok((0, 0))
                }
            }
        },
        Node::Index { index, optional } => match input {
            Value::List(items) => {
                let d = if ast.max_depth_ub <= FAST_WALK_DEPTH {
                    FAST_WALK_DEPTH - 1
                } else {
                    match resolve_index(items.len() as u64, index) {
                        Some(i) => ref_depth_ub(ast, &items[i as usize])?,
                        None => 0,
                    }
                };
                Ok((1, d))
            }
            Value::Null => Ok((1, 0)),
            _ => {
                if optional {
                    Ok((0, 0))
                } else {
                    fail_index_i64(input, index)?;
                    Ok((0, 0))
                }
            }
        },
        Node::Iterate(optional) => match input {
            Value::List(items) => {
                let n = items.len() as u64;
                let d = if n == 0 {
                    0u64
                } else if ast.max_depth_ub <= FAST_WALK_DEPTH
                    || !has_depth_at_least(input, FAST_WALK_DEPTH)
                {
                    FAST_WALK_DEPTH - 1
                } else {
                    ref_depth_ub(ast, input)? - 1
                };
                Ok((n, d))
            }
            Value::Object(JsonObj { values, .. }) => {
                let n = values.len() as u64;
                let d = if n == 0 {
                    0u64
                } else if ast.max_depth_ub <= FAST_WALK_DEPTH
                    || !has_depth_at_least(input, FAST_WALK_DEPTH)
                {
                    FAST_WALK_DEPTH - 1
                } else {
                    ref_depth_ub(ast, input)? - 1
                };
                Ok((n, d))
            }
            _ => {
                if optional {
                    Ok((0, 0))
                } else {
                    fail_iterate(input)?;
                    Ok((0, 0))
                }
            }
        },
        Node::Array(body) => match body {
            None => Ok((1, 1)),
            Some(b) => {
                let (inner_n, inner_d) = eval_count_depth(ast, b, input)?;
                let arr_d = finish_virtual_array_depth(ast, inner_n, inner_d)?;
                Ok((1, arr_d))
            }
        },
        Node::Comma {
            left: c_left,
            right: c_right,
        } => {
            if !matches!(ast.nodes[c_left.raw as usize], Node::Comma { .. }) {
                let (n1, d1) = eval_count_depth(ast, c_left, input)?;
                let (n2, d2) = eval_count_depth(ast, c_right, input)?;
                let d = if n1 > 0 && n2 > 0 {
                    if d1 > d2 { d1 } else { d2 }
                } else if n1 > 0 {
                    d1
                } else {
                    d2
                };
                return Ok((n1 + n2, d));
            }
            let mut parts: Vec<NodeId> = Vec::new();
            let mut cur: NodeId = id;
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
            let mut total: u64 = 0;
            let mut max_d: u64 = 0;
            let mut i: u64 = parts.len() as u64;
            while i > 0 {
                i = i - 1;
                let (c, d) = eval_count_depth(ast, parts[i as usize], input)?;
                total = checked_count_add(total, c)?;
                if c > 0 && d > max_d {
                    max_d = d;
                }
            }
            Ok((total, max_d))
        }
        Node::Call { op, arg } => {
            match arg {
                Some(arg_id) => {
                    if matches!(op, Builtin::Select) {
                        let hits = eval_truthy_count(ast, arg_id, input)?;
                        let d = if hits > 0 {
                            ref_depth_ub(ast, input)?
                        } else {
                            0
                        };
                        return Ok((hits, d));
                    }
                }
                None => match op {
                    Builtin::Empty => return Ok((0, 0)),
                    Builtin::Values => {
                        return Ok(if matches!(input, Value::Null) {
                            (0, 0)
                        } else {
                            (1, ref_depth_ub(ast, input)?)
                        });
                    }
                    Builtin::Type | Builtin::Not | Builtin::Tostring | Builtin::Tojson => {
                        return Ok((1, 0));
                    }
                    _ => {}
                },
            }
            let mut tmp: Vec<Value> = Vec::new();
            let end_13__ = 'defer_13: {
                match eval_into(ast, id, input, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e),
                };
                let d = match buf_max_depth_ub(ast, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e),
                };
                Ok((tmp.len() as u64, d))
            };
            drain_buf_iter(&mut tmp);
            end_13__
        }
        Node::Pipe { left, right } => {
            if !(multiple(&ast.flow, left)
                && !matches!(ast.nodes[left.raw as usize], Node::Iterate(_)))
            {
                match ast.nodes[left.raw as usize] {
                    Node::Iterate(optional) => match input {
                        Value::List(items) => {
                            let mut total: u64 = 0;
                            let mut max_d: u64 = 0;
                            for i in 0..items.len() as u64 {
                                let (c, d) = eval_count_depth(ast, right, &items[i as usize])?;
                                total = checked_count_add(total, c)?;
                                if c > 0 && d > max_d {
                                    max_d = d;
                                }
                            }
                            return Ok((total, max_d));
                        }
                        Value::Object(JsonObj { values, .. }) => {
                            let mut total: u64 = 0;
                            let mut max_d: u64 = 0;
                            for i in 0..values.len() as u64 {
                                let (c, d) = eval_count_depth(ast, right, &values[i as usize])?;
                                total = checked_count_add(total, c)?;
                                if c > 0 && d > max_d {
                                    max_d = d;
                                }
                            }
                            return Ok((total, max_d));
                        }
                        _ => {
                            if optional {
                                return Ok((0, 0));
                            } else {
                                fail_iterate(input)?;
                                return Ok((0, 0));
                            }
                        }
                    },
                    Node::Field { ref name, optional } => match input {
                        Value::Object(obj) => match json_obj_find_idx(obj, name) {
                            Some(i) => {
                                return eval_count_depth(ast, right, &obj.values[i as usize]);
                            }
                            None => return eval_count_depth(ast, right, &Value::Null),
                        },
                        Value::Null => return eval_count_depth(ast, right, &Value::Null),
                        _ => {
                            if optional {
                                return Ok((0, 0));
                            } else {
                                fail_field(input, name)?;
                                return Ok((0, 0));
                            }
                        }
                    },
                    Node::Identity => return eval_count_depth(ast, right, input),
                    Node::Call {
                        op: Builtin::Select,
                        arg: Some(pred),
                    } => {
                        let hits: u64 = eval_truthy_count(ast, pred, input)?;
                        if hits == 0 {
                            return Ok((0, 0));
                        }
                        let (rc, rd) = eval_count_depth(ast, right, input)?;
                        return Ok((hits * rc, if rc > 0 { rd } else { 0 }));
                    }
                    _ => {}
                }
            }
            let mut tmp: Vec<Value> = Vec::new();
            let end_16__ = 'defer_16: {
                match eval_into(ast, id, input, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                };
                let d = match buf_max_depth_ub(ast, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                };
                Ok((tmp.len() as u64, d))
            };
            drain_buf_iter(&mut tmp);
            end_16__
        }
        _ => {
            let mut tmp: Vec<Value> = Vec::new();
            let end_17__ = 'defer_17: {
                match eval_into(ast, id, input, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_17 Err(e),
                };
                let d = match buf_max_depth_ub(ast, &mut tmp) {
                    Ok(v) => v,
                    Err(e) => break 'defer_17 Err(e),
                };
                Ok((tmp.len() as u64, d))
            };
            drain_buf_iter(&mut tmp);
            end_17__
        }
    }
}

/// Counts outputs of a pre-flattened reverse-order pipe chain against a borrowed input and returns
/// `(count, max_elem_depth)` so `-s 'map(...) | length'` enforces the outer array wrapper depth once
/// all documents finish.
pub(crate) fn eval_pipe_steps_count_depth(
    ast: &mut Ast,
    steps: &[NodeId],
    input: &Value,
) -> Result<(u64, u64), Fault> {
    if steps.is_empty() {
        return Ok((1, ref_depth_ub(ast, input)?));
    }
    if steps.len() == 1 {
        return eval_count_depth(ast, steps[0], input);
    }
    let top = steps.len() as u64 - 1;
    for &id in steps.iter() {
        if multiple(&ast.flow, id) {
            let mut rest = Vec::with_capacity(top as usize);
            for i in 0..top {
                rest.push_grown(Cont {
                    id: steps[(top - i - 1) as usize],
                    env: ast.cur,
                    kind: ContKind::Step,
                });
            }
            return count_stream_depth(
                ast,
                steps[top as usize],
                input,
                &rest,
                SinkMode::Count,
                true,
            );
        }
    }
    let mut tmp = Vec::new();
    let end_20__ = 'defer_20: {
        match eval_pipe_slice(ast, steps, top, 0, input, &mut tmp) {
            Ok(v) => v,
            Err(e) => break 'defer_20 Err(e),
        };
        let d = match buf_max_depth_ub(ast, &mut tmp) {
            Ok(v) => v,
            Err(e) => break 'defer_20 Err(e),
        };
        Ok((tmp.len() as u64, d))
    };
    drain_buf_iter(&mut tmp);
    end_20__
}
