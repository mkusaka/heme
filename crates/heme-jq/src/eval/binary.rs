//! `apps/bjq/eval/binary.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct BinStep {
    pub node: NodeId,
    pub op: BinOp,
    pub right: NodeId,
}

pub(crate) fn is_short_circuit_op(op: BinOp) -> bool {
    matches!(op, BinOp::Alt) || matches!(op, BinOp::And) || matches!(op, BinOp::Or)
}

pub(crate) fn lhs_atom_frame_pure(ast: &Ast, id: NodeId) -> bool {
    match ast.nodes[id.raw as usize] {
        Node::Literal(..)
        | Node::Var(..)
        | Node::EnvVar { .. }
        | Node::Identity
        | Node::Field { .. } => true,
        _ => false,
    }
}

pub(crate) fn lhs_frame_pure(ast: &Ast, id: NodeId) -> bool {
    if lhs_atom_frame_pure(ast, id) {
        return true;
    }
    if let Node::Binary {
        op: BinOp::Alt,
        left,
        right,
    } = &ast.nodes[id.raw as usize]
    {
        return matches!(ast.nodes[left.raw as usize], Node::Field { .. })
            && lhs_atom_frame_pure(ast, *right);
    }
    false
}

pub(crate) fn try_apply_simple_lhs_into(
    ast: &Ast,
    op: BinOp,
    left: NodeId,
    rhs: &Value,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<Option<NodeId>, Fault> {
    let mut cur: NodeId = left;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Literal(value) => {
                out.push_grown(binary(op, value, rhs)?);
                return Ok(None);
            }
            Node::Var(index) => {
                out.push_grown(binary(op, &ast.vars[*index as usize].value, rhs)?);
                return Ok(None);
            }
            Node::EnvVar { levels, slot } => {
                let fr = frame_at(ast, *levels);
                if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                    return Err(runtime("internal: unbound variable"));
                }
                out.push_grown(binary(
                    op,
                    &ast.frames[fr as usize].vars[*slot as usize],
                    rhs,
                )?);
                return Ok(None);
            }
            Node::Identity => {
                out.push_grown(binary(op, input, rhs)?);
                return Ok(None);
            }
            Node::Field { name, optional } => {
                match input {
                    Value::Object(obj) => match json_obj_find_idx(obj, name) {
                        Some(i) => out.push_grown(binary(op, &obj.values[i as usize], rhs)?),
                        None => out.push_grown(binary(op, &Value::Null, rhs)?),
                    },
                    Value::Null => out.push_grown(binary(op, &Value::Null, rhs)?),
                    _ => {
                        if !*optional {
                            fail_field(input, name)?;
                        }
                    }
                }
                return Ok(None);
            }
            Node::Binary {
                op: BinOp::Alt,
                left: alt_l,
                right: alt_r,
            } => {
                if let Node::Field { name, optional } = &ast.nodes[alt_l.raw as usize] {
                    match input {
                        Value::Object(obj) => match json_obj_find_idx(obj, name) {
                            Some(i) => {
                                let fv = &obj.values[i as usize];
                                if truthy(fv) {
                                    out.push_grown(binary(op, fv, rhs)?);
                                    return Ok(None);
                                }
                                cur = *alt_r;
                            }
                            None => {
                                cur = *alt_r;
                            }
                        },
                        Value::Null => {
                            cur = *alt_r;
                        }
                        _ => {
                            if *optional {
                                cur = *alt_r;
                            } else {
                                fail_field(input, name)?;
                                return Ok(None);
                            }
                        }
                    }
                } else {
                    return Ok(Some(cur));
                }
            }
            _ => return Ok(Some(cur)),
        }
    }
}

pub(crate) fn apply_pure_lhs_into(
    ast: &Ast,
    op: BinOp,
    left: NodeId,
    rhs: &Value,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let _ = try_apply_simple_lhs_into(ast, op, left, rhs, input, out)?;
    Ok(())
}

/// Evaluates `left op rhs` for a single borrowed `rhs` without cloning operands when `left` is
/// a simple reference (`.field`, `.`, literal, `$var`).
pub(crate) fn apply_single_lhs_into(
    ast: &mut Ast,
    op: BinOp,
    left: NodeId,
    rhs: &Value,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match try_apply_simple_lhs_into(ast, op, left, rhs, input, out)? {
        Some(rem) => {
            let mut lefts: Vec<Value> = Vec::new();
            eval_into(ast, rem, input, &mut lefts)?;
            for i in 0..lefts.len() as u64 {
                out.push_grown(binary(op, &lefts[i as usize], rhs)?);
            }
            Ok(())
        }
        None => Ok(()),
    }
}

/// jq tests container identity before comparing children. Two reads of
/// one location share an array or object, even if it contains a NaN.
/// Prove that here, before evaluating a pipe can clone the selected value.
/// Constructors, generators and computed subscripts aren't stable reads.
/// Match only the accessed location, ignoring `optional`: a `Field` or
/// `Index` yields the same value whenever it succeeds, while `optional`
/// only controls whether a wrong-type input yields empty or faults when
/// evaluated.
pub(crate) fn same_read_step(left: &Node, right: &Node) -> bool {
    match left {
        Node::Identity => matches!(right, Node::Identity),
        Node::Var(index) => matches!(right, Node::Var(i) if *i == *index),
        Node::EnvVar { levels, slot } => {
            matches!(right, Node::EnvVar { levels: n, slot: s } if *n == *levels && *s == *slot)
        }
        Node::Field { name, .. } => matches!(right, Node::Field { name: key, .. } if key == name),
        Node::Index { index, .. } => matches!(right, Node::Index { index: i, .. } if *i == *index),
        _ => false,
    }
}

/// Unwraps `try`/`?` forms that never substitute another value: any `try`
/// around an infallible direct read, or a handlerless `try`/`?` that either
/// forwards the read unchanged or yields empty.
pub(crate) fn read_target(ast: &Ast, id: NodeId) -> NodeId {
    let mut node = infallible_read(ast, id);
    while let Node::Try {
        body,
        handler: None,
    } = &ast.nodes[node.raw as usize]
    {
        node = infallible_read(ast, *body);
    }
    node
}

pub(crate) fn canonical_read_steps(ast: &Ast, id: NodeId) -> Option<Vec<NodeId>> {
    let mut work: Vec<NodeId> = Vec::new();
    work.push_grown(id);
    let mut out: Vec<NodeId> = Vec::new();
    while !work.is_empty() {
        let step = read_target(ast, work.pop().expect("pop of an empty buffer"));
        if let Node::Pipe { left, right } = &ast.nodes[step.raw as usize] {
            work.push_grown(*right);
            work.push_grown(*left);
            continue;
        }
        if matches!(ast.nodes[step.raw as usize], Node::Identity) {
            continue;
        }
        if matches!(ast.nodes[step.raw as usize], Node::EnvVar { .. }) {
            match read_origin(ast, step) {
                ReadOrigin::Input => continue,
                ReadOrigin::Selector(sel) if out.is_empty() => {
                    let prefix = flatten_forward(ast, sel);
                    for &p in prefix.iter() {
                        out.push_grown(p);
                    }
                    continue;
                }
                _ => {}
            }
        }
        if out.is_empty() {
            if !matches!(
                ast.nodes[step.raw as usize],
                Node::Var(_) | Node::EnvVar { .. } | Node::Field { .. } | Node::Index { .. }
            ) {
                return None;
            }
        } else if !matches!(
            ast.nodes[step.raw as usize],
            Node::Field { .. } | Node::Index { .. }
        ) {
            return None;
        }
        out.push_grown(step);
    }
    Some(out)
}

pub(crate) fn compares_same_read(
    ast: &Ast,
    op: BinOp,
    left_node: NodeId,
    right_node: NodeId,
) -> bool {
    if !matches!(op, BinOp::Eq | BinOp::Ne) {
        return false;
    }
    let Some(a) = canonical_read_steps(ast, left_node) else {
        return false;
    };
    let Some(b) = canonical_read_steps(ast, right_node) else {
        return false;
    };
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if !same_read_step(
            &ast.nodes[a[i as usize].raw as usize],
            &ast.nodes[b[i as usize].raw as usize],
        ) {
            return false;
        }
    }
    true
}

pub(crate) fn compare_self(op: BinOp, v: &Value) -> Value {
    let equal = matches!(v, Value::List(_) | Value::Object(_)) || value_eq(v, v);
    Value::Bool(if matches!(op, BinOp::Eq) {
        equal
    } else {
        !equal
    })
}

/// Evaluates a single non-nested binary node: `//`, `and`, `or` evaluate left-to-right with
/// short-circuiting; all other binary operators evaluate **RHS outer, LHS inner** matching
/// jq 1.7 (so `(1,2)+(10,20)` yields `11,12,21,22`, and `(1/0)+empty` yields nothing).
pub(crate) fn eval_binary_node_into(
    ast: &mut Ast,
    id: NodeId,
    op: BinOp,
    left: NodeId,
    right: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let same_read: bool =
        id.raw < ast.same_read_eq.len() as u64 && ast.same_read_eq[id.raw as usize];
    if same_read {
        if matches!(ast.nodes[right.raw as usize], Node::Identity) {
            out.push_grown(compare_self(op, input));
        } else {
            // Evaluate `right` once in jq's RHS-outer order so optionality
            // keeps its exact fault/empty outcome even when `left` and `right`
            // differ in `?`. Once `right` yields a value, every step succeeded,
            // so `left` would succeed on the exact same location.
            let mut selected = Vec::new();
            let end_7__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_7: {
                rt::Flow::Value({
                    match eval_into(ast, right, input, &mut selected) {
                        Ok(v) => v,
                        Err(e) => break 'defer_7 rt::Flow::Return(Err(e)),
                    };
                    if !selected.is_empty() {
                        out.push_grown(compare_self(op, &selected[0]));
                    }
                })
            };
            drain_buf_iter(&mut selected);
            match end_7__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        return Ok(());
    }
    if matches!(op, BinOp::Alt)
        && let Node::Field { ref name, optional } = ast.nodes[left.raw as usize]
    {
        match input {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => {
                    let fv = &obj.values[i as usize];
                    if truthy(fv) {
                        out.push_grown(clone_value(fv));
                    } else {
                        eval_into(ast, right, input, out)?;
                    }
                }
                None => eval_into(ast, right, input, out)?,
            },
            Value::Null => eval_into(ast, right, input, out)?,
            _ => {
                if optional {
                    eval_into(ast, right, input, out)?;
                } else {
                    fail_field(input, name)?;
                }
            }
        }
        return Ok(());
    }
    if is_short_circuit_op(op) {
        let mut lefts: Vec<Value> = Vec::new();
        let end_8__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_8: {
            let mut held = eval_held(ast, left, input, &mut lefts);
            let end_9__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_9: {
                match apply_short_circuit_into(ast, op, &lefts, right, input, &mut held, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 rt::Flow::Return(Err(e)),
                };
                match raise_held(ast, &mut held) {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 rt::Flow::Return(Err(e)),
                };
                break 'defer_9 rt::Flow::Return(Ok(()));
            };
            drop_held_fault(&mut held);
            match end_9__ {
                rt::Flow::Return(v) => break 'defer_8 rt::Flow::Return(v),
            }
        };
        drain_buf_iter(&mut lefts);
        match end_8__ {
            rt::Flow::Return(v) => return v,
        }
    }
    if matches!(op, BinOp::Add)
        && let Node::Literal(Value::Str(prefix_s)) = &ast.nodes[left.raw as usize]
        && let Node::Pipe {
            left: inner_l,
            right: inner_r,
        } = &ast.nodes[right.raw as usize]
        && matches!(
            ast.nodes[inner_r.raw as usize],
            Node::Call {
                op: Builtin::Tostring,
                arg: None
            }
        )
    {
        if let Some(loc) = resolve_env_var_ref(ast, *inner_l) {
            let (fr, slot) = loc;
            out.push_grown(Value::Str(format_prefixed_value_str(
                prefix_s,
                &ast.frames[fr as usize].vars[slot as usize],
            )));
            return Ok(());
        }
    }
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[right.raw as usize]) } {
        Node::Literal(value) => {
            apply_single_lhs_into(ast, op, left, value, input, out)?;
            return Ok(());
        }
        Node::Var(index) => {
            // SAFETY: nothing here changes `vars`.
            let value = unsafe { rt::held(&ast.vars[*index as usize].value) };
            apply_single_lhs_into(ast, op, left, value, input, out)?;
            return Ok(());
        }
        Node::EnvVar { levels, slot } => {
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            if lhs_frame_pure(ast, left) {
                apply_pure_lhs_into(
                    ast,
                    op,
                    left,
                    &ast.frames[fr as usize].vars[*slot as usize],
                    input,
                    out,
                )?;
                return Ok(());
            }
            let rv = clone_value(&ast.frames[fr as usize].vars[*slot as usize]);
            let mut rv_scope = Scoped::new(rv, drop_value_iter);
            let rv = &mut *rv_scope;
            apply_single_lhs_into(ast, op, left, rv, input, out)?;
            return Ok(());
        }
        Node::Identity => {
            apply_single_lhs_into(ast, op, left, input, input, out)?;
            return Ok(());
        }
        Node::Field { name, optional } => {
            match input {
                Value::Object(obj) => match json_obj_find_idx(obj, name) {
                    Some(i) => {
                        apply_single_lhs_into(ast, op, left, &obj.values[i as usize], input, out)?
                    }
                    None => apply_single_lhs_into(ast, op, left, &Value::Null, input, out)?,
                },
                Value::Null => apply_single_lhs_into(ast, op, left, &Value::Null, input, out)?,
                _ => {
                    if !*optional {
                        fail_field(input, name)?;
                    }
                }
            }
            return Ok(());
        }
        _ => {}
    }
    let mut rights: Vec<Value> = Vec::new();
    eval_into(ast, right, input, &mut rights)?;
    if rights.is_empty() {
        return Ok(());
    }
    if rights.len() == 1 {
        apply_single_lhs_into(ast, op, left, &rights[0], input, out)?;
        return Ok(());
    }
    let mut lefts: Vec<Value> = Vec::new();
    eval_into(ast, left, input, &mut lefts)?;
    if lefts.is_empty() {
        return Ok(());
    }
    for r in 0..rights.len() as u64 {
        let rv = &rights[r as usize];
        for l in 0..lefts.len() as u64 {
            out.push_grown(binary(op, &lefts[l as usize], rv)?);
        }
    }
    Ok(())
}

/// Evaluates a contiguous non-short-circuit slice `steps[lo..hi]` (`steps[hi-1]` applied first,
/// `steps[lo]` applied last) against `base_left` in exact jq 1.7 RHS-outer, LHS-inner order,
/// using one flat buffer for all RHS values so 50,000-term chains stay O(1) stack.
pub(crate) fn eval_strict_chain_into(
    ast: &mut Ast,
    steps: &[BinStep],
    lo: u64,
    hi: u64,
    base_node: Option<NodeId>,
    seed: Vec<Value>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let count: u64 = hi - lo;
    let mut r_pool: Vec<Value> = Vec::new();
    let mut r_spans: Vec<Span> = Vec::with_capacity(count as usize);
    for k in 0..count {
        let s: u64 = r_pool.len() as u64;
        eval_into(ast, steps[(lo + k) as usize].right, input, &mut r_pool)?;
        let e: u64 = r_pool.len() as u64;
        if e == s {
            return Ok(());
        }
        r_spans.push_grown(Span { start: s, end: e });
    }
    let mut lefts: Vec<Value> = seed;
    let mut k: u64 = count;
    if let Some(bn) = base_node {
        if k > 0
            && steps[(hi - 1) as usize].node.raw < ast.same_read_eq.len() as u64
            && ast.same_read_eq[steps[(hi - 1) as usize].node.raw as usize]
        {
            k -= 1;
            lefts.push_grown(compare_self(
                steps[(hi - 1) as usize].op,
                &r_pool[r_spans[k as usize].start as usize],
            ));
        } else {
            eval_into(ast, bn, input, &mut lefts)?;
        }
    }
    while k > 0 {
        k -= 1;
        if lefts.is_empty() {
            return Ok(());
        }
        let sp: Span = r_spans[k as usize];
        let op: BinOp = steps[(lo + k) as usize].op;
        if k == 0 {
            for r in sp.start..sp.end {
                let rv = &r_pool[r as usize];
                for l in 0..lefts.len() as u64 {
                    out.push_grown(binary(op, &lefts[l as usize], rv)?);
                }
            }
            return Ok(());
        }
        let mut next: Vec<Value> = Vec::new();
        for r in sp.start..sp.end {
            let rv = &r_pool[r as usize];
            for l in 0..lefts.len() as u64 {
                next.push_grown(binary(op, &lefts[l as usize], rv)?);
            }
        }
        lefts = next;
    }
    move_buf_into(lefts, out);
    Ok(())
}

/// Combines `lefts` with `r_pool[sp]` under strict `op` in jq's RHS-outer, LHS-inner order.
pub(crate) fn apply_strict_span_into(
    op: BinOp,
    lefts: &Vec<Value>,
    r_pool: &Vec<Value>,
    sp: Span,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    for r in sp.start..sp.end {
        let rv = &r_pool[r as usize];
        for l in 0..lefts.len() as u64 {
            out.push_grown(binary(op, &lefts[l as usize], rv)?);
        }
    }
    Ok(())
}

/// Evaluates a left-nested binary operator chain iteratively in O(1) call stack, honoring
/// left-to-right short-circuiting for `//`/`and`/`or` and jq 1.7's RHS-outer order for strict ops.
/// The chain ends at an operand product, which streams so a fault keeps the pairs before it.
pub(crate) fn eval_binary_into(
    ast: &mut Ast,
    start: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut steps: Vec<BinStep> = Vec::new();
    let mut cur: NodeId = start;
    let mut has_sc: bool = false;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Binary { op, left, right }
                if !matches!(ast.flow[cur.raw as usize], Flow::Product) =>
            {
                if is_short_circuit_op(*op) {
                    has_sc = true;
                }
                steps.push_grown(BinStep {
                    node: cur,
                    op: *op,
                    right: *right,
                });
                cur = *left;
            }
            _ => break,
        }
    }
    if !has_sc {
        eval_strict_chain_into(
            ast,
            &steps,
            0,
            steps.len() as u64,
            Some(cur),
            Vec::new(),
            input,
            out,
        )?;
        return Ok(());
    }
    // Evaluate enclosing strict RHS operands outer-to-inner before descending into inner
    // short-circuit left segments; an empty strict RHS clears the entire sub-chain at `hi`.
    let n: u64 = steps.len() as u64;
    let mut r_pool: Vec<Value> = Vec::new();
    let end_21__ = 'defer_21: {
        let mut r_spans: Vec<Span> = Vec::new();
        let mut hi: u64 = 0;
        while hi < n {
            if !is_short_circuit_op(steps[hi as usize].op) {
                let s: u64 = r_pool.len() as u64;
                match eval_into(ast, steps[hi as usize].right, input, &mut r_pool) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e),
                };
                let e: u64 = r_pool.len() as u64;
                if e == s {
                    break;
                }
                r_spans.push_grown(Span { start: s, end: e });
            }
            hi += 1;
        }
        if hi == 0 {
            break 'defer_21 Ok(());
        }
        let mut lefts: Vec<Value> = Vec::new();
        let end_23__ = {
            let mut held: Option<HeldFault> = None;
            let end_24__ = 'defer_24: {
                let mut r_idx: u64 = r_spans.len() as u64;
                if hi == n {
                    if !is_short_circuit_op(steps[(n - 1) as usize].op)
                        && steps[(n - 1) as usize].node.raw < ast.same_read_eq.len() as u64
                        && ast.same_read_eq[steps[(n - 1) as usize].node.raw as usize]
                    {
                        r_idx -= 1;
                        hi -= 1;
                        lefts.push_grown(compare_self(
                            steps[(n - 1) as usize].op,
                            &r_pool[r_spans[r_idx as usize].start as usize],
                        ));
                    } else {
                        held = eval_held(ast, cur, input, &mut lefts);
                    }
                }
                while hi > 0 {
                    hi -= 1;
                    let step: BinStep = steps[hi as usize];
                    if is_short_circuit_op(step.op) {
                        if hi == 0 {
                            match apply_short_circuit_into(
                                ast, step.op, &lefts, step.right, input, &mut held, out,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_24 Err(e),
                            };
                            match raise_held(ast, &mut held) {
                                Ok(v) => v,
                                Err(e) => break 'defer_24 Err(e),
                            };
                            break 'defer_24 Ok(());
                        }
                        let mut next: Vec<Value> = Vec::new();
                        if let Err(err) = apply_short_circuit_into(
                            ast, step.op, &lefts, step.right, input, &mut held, &mut next,
                        ) {
                            drain_buf_iter(&mut next);
                            break 'defer_24 Err(err);
                        }
                        drain_buf_iter(&mut lefts);
                        lefts = next;
                    } else {
                        r_idx -= 1;
                        if lefts.is_empty() {
                            continue;
                        }
                        let sp: Span = r_spans[r_idx as usize];
                        if hi == 0 {
                            match apply_strict_span_into(step.op, &lefts, &r_pool, sp, out) {
                                Ok(v) => v,
                                Err(e) => break 'defer_24 Err(e),
                            };
                            match raise_held(ast, &mut held) {
                                Ok(v) => v,
                                Err(e) => break 'defer_24 Err(e),
                            };
                            break 'defer_24 Ok(());
                        }
                        let mut next: Vec<Value> = Vec::new();
                        if let Err(err) =
                            apply_strict_span_into(step.op, &lefts, &r_pool, sp, &mut next)
                        {
                            drain_buf_iter(&mut next);
                            break 'defer_24 Err(err);
                        }
                        drain_buf_iter(&mut lefts);
                        lefts = next;
                    }
                }
                reverse_buf(&mut lefts);
                while !lefts.is_empty() {
                    out.push_grown(lefts.pop().expect("pop of an empty buffer"));
                }
                raise_held(ast, &mut held)
            };
            drop_held_fault(&mut held);
            end_24__
        };
        drain_buf_iter(&mut lefts);
        end_23__
    };
    drain_buf_iter(&mut r_pool);
    end_21__
}

/// Short-circuiting `//`, `and`, and `or` matching jq 1.7: `false and (1/0)` -> `false`,
/// `true or (1/0)` -> `true`, `false and empty` -> `false`, `true or empty` -> `true`.
/// `held` is the fault that ended `lefts`: `//` then never tries its right side.
pub(crate) fn apply_short_circuit_into(
    ast: &mut Ast,
    op: BinOp,
    lefts: &Vec<Value>,
    right: NodeId,
    input: &Value,
    held: &mut Option<HeldFault>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(op, BinOp::Alt) {
        let mut any: bool = false;
        for i in 0..lefts.len() as u64 {
            let v = &lefts[i as usize];
            if truthy(v) {
                any = true;
                out.push_grown(clone_value(v));
            }
        }
        if !any && matches!(held, None) {
            *held = eval_held(ast, right, input, out);
        }
        return Ok(());
    }
    let is_and: bool = matches!(op, BinOp::And);
    for i in 0..lefts.len() as u64 {
        let lt: bool = truthy(&lefts[i as usize]);
        if (is_and && !lt) || (!is_and && lt) {
            out.push_grown(Value::Bool(!is_and));
        } else {
            let mut rights: Vec<Value> = Vec::new();
            eval_into(ast, right, input, &mut rights)?;
            for k in 0..rights.len() as u64 {
                out.push_grown(Value::Bool(truthy(&rights[k as usize])));
            }
        }
    }
    Ok(())
}
