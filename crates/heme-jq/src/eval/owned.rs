//! `apps/bjq/eval/owned.blood`.
use crate::*;

/// Whether `id` never reads the input value `.`: literals, variables, and operators over them.
/// Walks iteratively (checking `right` before `left` so left-nested chains stay O(1) stack/heap).
pub(crate) fn input_free(ast: &Ast, id: NodeId) -> bool {
    let mut todo: Vec<NodeId> = Vec::new();
    let mut cur = id;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. } => {}
            Node::Pipe { left, .. } => {
                cur = *left;
                continue;
            }
            Node::Comma { left, right } | Node::Binary { left, right, .. } => {
                todo.push_grown(*left);
                cur = *right;
                continue;
            }
            Node::If { cond, then, els } => {
                todo.push_grown(*els);
                todo.push_grown(*then);
                cur = *cond;
                continue;
            }
            Node::Object(entries) => {
                for i in 0..entries.len() as u64 {
                    if let Key::Expr(node) = &entries[i as usize].key {
                        todo.push_grown(*node);
                    }
                    todo.push_grown(entries[i as usize].value);
                }
            }
            Node::Array(Some(value)) => {
                cur = *value;
                continue;
            }
            Node::Array(None) => {}
            _ => return false,
        }
        if todo.is_empty() {
            return true;
        }
        cur = todo.pop().expect("pop of an empty buffer");
    }
}

/// Conservative per-node analysis: can evaluating node id inspect its input dot?
pub(crate) fn node_reads_dot(ast: &Ast, id: NodeId, reads: &[bool]) -> bool {
    match &ast.nodes[id.raw as usize] {
        Node::Identity
        | Node::Recurse
        | Node::Field { .. }
        | Node::Index { .. }
        | Node::Slice { .. }
        | Node::Iterate(..)
        | Node::Regex(..) => true,
        Node::Literal(..) | Node::Var(..) | Node::EnvVar { .. } | Node::FreshLabel => false,
        Node::Pipe { left, .. } => reads[left.raw as usize],
        Node::Comma { left, right } | Node::Binary { left, right, .. } => {
            reads[left.raw as usize] || reads[right.raw as usize]
        }
        Node::Negate(operand) => reads[operand.raw as usize],
        Node::Array(body) => match *body {
            Some(value) => reads[value.raw as usize],
            None => false,
        },
        Node::Object(entries) => {
            for i in 0..entries.len() as u64 {
                let entry = &entries[i as usize];
                if let Key::Expr(node) = &entry.key
                    && reads[node.raw as usize]
                {
                    return true;
                }
                if reads[entry.value.raw as usize] {
                    return true;
                }
            }
            false
        }
        Node::If { cond, then, els } => {
            reads[cond.raw as usize] || reads[then.raw as usize] || reads[els.raw as usize]
        }
        Node::DynIndex { target, key, .. } => reads[target.raw as usize] || reads[key.raw as usize],
        Node::DynSlice {
            target, from, to, ..
        } => {
            if reads[target.raw as usize] {
                return true;
            }
            if let Some(node) = *from
                && reads[node.raw as usize]
            {
                return true;
            }
            if let Some(node) = *to
                && reads[node.raw as usize]
            {
                return true;
            }
            false
        }
        Node::Call { .. } | Node::Call2 { .. } | Node::Call3 { .. } | Node::Call4 { .. } => true,
        Node::CallParam { .. } => true,
        Node::CallUser { func, args, .. } => {
            if reads[ast.funcs[*func as usize].body.raw as usize] {
                return true;
            }
            for i in 0..args.len() as u64 {
                if reads[args[i as usize].raw as usize] {
                    return true;
                }
            }
            false
        }
        Node::Try { body, handler } => {
            if reads[body.raw as usize] {
                return true;
            }
            match *handler {
                Some(node) => reads[node.raw as usize],
                None => false,
            }
        }
        Node::Bind { expr, body, .. } => reads[expr.raw as usize] || reads[body.raw as usize],
        Node::Reduce {
            expr, init, update, ..
        } => reads[expr.raw as usize] || reads[init.raw as usize] || reads[update.raw as usize],
        Node::Foreach {
            expr,
            init,
            update,
            extract,
            ..
        } => {
            if reads[expr.raw as usize] || reads[init.raw as usize] || reads[update.raw as usize] {
                return true;
            }
            match *extract {
                Some(node) => reads[node.raw as usize],
                None => false,
            }
        }
        Node::Assign { .. } | Node::Del(..) => true,
    }
}

/// Fixed-point precomputation of node_reads_dot for every node of the query.
pub(crate) fn plan_reads_dot(ast: &Ast) -> Vec<bool> {
    let n: u64 = ast.nodes.len() as u64;
    let mut reads: Vec<bool> = vec![false; n as usize];
    let mut changed: bool = true;
    while changed {
        changed = false;
        let mut i: u64 = 0;
        while i < n {
            let flag: bool = node_reads_dot(ast, NodeId { raw: i }, &reads);
            if !reads[i as usize] && flag {
                reads[i as usize] = true;
                changed = true;
            }
            i += 1;
        }
    }
    reads
}

#[inline]
pub(crate) fn reads_dot_at(ast: &Ast, id: NodeId) -> bool {
    if id.raw < ast.reads_dot.len() as u64 {
        ast.reads_dot[id.raw as usize]
    } else {
        true
    }
}

/// Whether any remaining continuation at or after at evaluates an expression that reads dot.
pub(crate) fn conts_read_dot(ast: &Ast, conts: &Vec<Cont>, at: u64) -> bool {
    let mut i: u64 = at;
    while i < conts.len() as u64 {
        let cont: Cont = conts[i as usize];
        if matches!(cont.kind, ContKind::Step) {
            if reads_dot_at(ast, cont.id) {
                return true;
            }
        } else {
            return true;
        }
        i += 1;
    }
    false
}

/// Precomputation for container-identity Eq/Ne comparisons (same_read_eq[node]).
pub(crate) fn plan_same_read_eq(ast: &Ast) -> Vec<bool> {
    let n: u64 = ast.nodes.len() as u64;
    let mut flags: Vec<bool> = vec![false; n as usize];
    for i in 0..n {
        if let Node::Binary { op, left, right } = &ast.nodes[i as usize] {
            if (matches!(*op, BinOp::Eq) || matches!(*op, BinOp::Ne))
                && compares_same_read(ast, *op, *left, *right)
            {
                flags[i as usize] = true;
            }
        }
    }
    flags
}

/// Evaluates `id` against an owned `input`, moving `input` (or sorting/reversing its buffer in
/// place) when `id` consumes ownership instead of cloning.
pub(crate) fn eval_borrowed_drop_owned(
    ast: &mut Ast,
    id: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let err_opt: Option<Fault> = match 'try_9: {
        match eval_into(ast, id, &input, out) {
            Ok(v) => v,
            Err(e) => break 'try_9 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    drop_value_iter(input);
    if let Some(err) = &err_opt {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn eval_limited_drop_owned(
    ast: &mut Ast,
    id: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut holder = vec![input];
    let end_10__ = { eval_limited_buf(ast, id, &holder[0], None, out) };
    drain_buf_iter(&mut holder);
    end_10__
}

pub(crate) fn eval_owned_into(
    ast: &mut Ast,
    id: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(ast.flow[id.raw as usize], Flow::Product) {
        eval_limited_drop_owned(ast, id, input, out)?;
        return Ok(());
    }
    // SAFETY: nothing here changes `nodes`.
    match unsafe { rt::held(&ast.nodes[id.raw as usize]) } {
        Node::Identity => {
            out.push_grown(input);
            Ok(())
        }
        Node::Field { name, optional } => field_owned_into(input, name, *optional, out),
        Node::Index { index, optional } => index_owned_into(input, *index, *optional, out),
        Node::Array(Some(b)) => {
            let mut items: Vec<Value> = Vec::new();
            eval_owned_into(ast, *b, input, &mut items)?;
            out.push_grown(guard_container_depth(ast, Value::List(items), 1)?);
            Ok(())
        }
        Node::Object(entries) => object_owned_into(ast, entries, input, out),
        Node::If { .. } => eval_if_owned_into(ast, id, input, out),
        Node::Iterate(optional) => iterate_owned_into(input, *optional, out),
        Node::Call { op, arg } => builtin_owned_into(ast, *op, *arg, input, out),
        Node::Call2 {
            op: Builtin::Setpath,
            a,
            b,
        } => setpath_owned_into(ast, *a, *b, input, out),
        Node::Call2 { .. } | Node::Call3 { .. } | Node::Call4 { .. } => {
            eval_borrowed_drop_owned(ast, id, input, out)
        }
        Node::CallUser { func, holder, args } => {
            eval_user_call_owned_into(ast, id, *func, *holder, args, input, out)
        }
        Node::CallParam { holder, slot, .. } => {
            eval_call_param_owned_into(ast, id, *holder, *slot, input, out)
        }
        Node::Bind {
            expr,
            pattern,
            body,
        } => eval_bind_owned_into(ast, id, *expr, pattern, *body, input, out),
        Node::Try { body, handler } => eval_try_owned_into(ast, id, *body, *handler, input, out),
        Node::Assign { path, op, rhs } => eval_assign_owned_into(ast, *path, *op, *rhs, input, out),
        Node::Del(path) => eval_del_owned_into(ast, *path, input, out),
        Node::Binary {
            op: BinOp::Add,
            left,
            ..
        } => {
            let keep_borrowed = match ast.nodes[left.raw as usize] {
                Node::Identity => {
                    !matches!(input, Value::List(_) | Value::Object(_) | Value::Str(_))
                }
                Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. } => true,
                Node::Field { .. } | Node::Index { .. } => {
                    !matches!(input, Value::List(_) | Value::Object(_))
                }
                _ => false,
            };
            if keep_borrowed {
                eval_borrowed_drop_owned(ast, id, input, out)?;
                return Ok(());
            }
            eval_bin_owned_into(ast, OwnedBinOp::Add, id, input, out)
        }
        Node::Binary {
            op: BinOp::Mul,
            left,
            right,
        } if matches!(input, Value::Object(_)) && mul_chain_starts_at_dot(ast, *left) => {
            if matches!(ast.nodes[left.raw as usize], Node::Identity)
                && matches!(
                    ast.nodes[right.raw as usize],
                    Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. }
                )
            {
                out.push_grown(mul_owned_direct(ast, input, *right)?);
                return Ok(());
            }
            if mul_keeps_borrowed(ast, *left, *right, &input)? {
                eval_borrowed_drop_owned(ast, id, input, out)?;
                return Ok(());
            }
            eval_bin_owned_into(ast, OwnedBinOp::Mul, id, input, out)
        }
        Node::Pipe { left, right } => {
            if multiple(&ast.flow, id) {
                eval_limited_drop_owned(ast, id, input, out)?;
                return Ok(());
            }
            if !matches!(ast.nodes[left.raw as usize], Node::Pipe { .. })
                && !matches!(ast.nodes[right.raw as usize], Node::Pipe { .. })
            {
                if matches!(ast.nodes[left.raw as usize], Node::Identity) {
                    eval_owned_into(ast, *right, input, out)?;
                    return Ok(());
                }
                if wants_owned_step(ast, *left)
                    && !(!ast.effects && is_fused_pipe_pair(ast, *left, *right))
                {
                    let mut firsts: Vec<Value> = Vec::new();
                    eval_owned_into(ast, *left, input, &mut firsts)?;
                    drain_step(ast, *right, firsts, out)?;
                    return Ok(());
                }
                let err_opt: Option<Fault> = match 'try_11: {
                    match eval_pipe_pair(ast, *left, *right, &input, out) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(err) => Some(err.clone()),
                };
                drop_value_iter(input);
                if let Some(err) = &err_opt {
                    return Err(err.clone());
                }
                return Ok(());
            }
            let steps: Vec<NodeId> = flatten_pipe(ast, id);
            eval_pipe_steps_owned_into(ast, &steps, input, out)
        }
        _ => eval_borrowed_drop_owned(ast, id, input, out),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OwnedBinOp {
    Add,
    Mul,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OwnedRhs {
    Pooled(Span),
    Direct(NodeId),
}

/// Whether `id` is a frame-pure atom whose borrowed value always fails as the RHS of `op`
/// against an `.Object` LHS. Caller ensures `input is .Object`.
pub(crate) fn is_borrowed_obj_rhs_mismatch(
    ast: &Ast,
    op: OwnedBinOp,
    id: NodeId,
    input: &Value,
) -> Result<bool, Fault> {
    if !lhs_atom_frame_pure(ast, id) {
        return Ok(false);
    }
    // `with_borrowed_atom` returns `Option<Value>`; `.Some(.Null)` encodes `true`.
    Ok(matches!(
        with_borrowed_atom(
            ast,
            id,
            input,
            |rv| -> Result<_, std::convert::Infallible> {
                let ok = match op {
                    OwnedBinOp::Mul => matches!(rv, Value::Object(_)),
                    OwnedBinOp::Add => matches!(rv, Value::Object(_) | Value::Null),
                };
                if ok { Ok(None) } else { Ok(Some(Value::Null)) }
            }
        )
        .map_err(|e| match e {
            rt::OneOf2::A(e) => match e {},
            rt::OneOf2::B(e) => e,
        })?,
        Some(_)
    ))
}

/// Whether a depth-1 or depth-2 `.Mul` node rooted at `.` should stay on [[eval_binary_node_one]]
/// so a mismatched `.Field` RHS, an inner `.Add` mismatch, or an inner `.Mul` mismatch beneath an
/// outer `.`/`.Field` RHS (which aliases `input`) is rejected without cloning. Direct `.Mul`
/// atoms are borrowed by [[mul_owned_direct]] instead.
pub(crate) fn mul_keeps_borrowed(
    ast: &Ast,
    left: NodeId,
    right: NodeId,
    input: &Value,
) -> Result<bool, Fault> {
    match &ast.nodes[left.raw as usize] {
        Node::Identity => Ok(matches!(ast.nodes[right.raw as usize], Node::Field { .. })
            && is_borrowed_obj_rhs_mismatch(ast, OwnedBinOp::Mul, right, input)?),
        Node::Binary {
            op: inner_op,
            left: ll,
            right: inner_r,
        } if matches!(ast.nodes[ll.raw as usize], Node::Identity) => {
            if matches!(ast.nodes[right.raw as usize], Node::Field { .. })
                && is_borrowed_obj_rhs_mismatch(ast, OwnedBinOp::Mul, right, input)?
            {
                return Ok(true);
            }
            match *inner_op {
                BinOp::Add => is_borrowed_obj_rhs_mismatch(ast, OwnedBinOp::Add, *inner_r, input),
                BinOp::Mul => Ok(
                    (matches!(ast.nodes[inner_r.raw as usize], Node::Field { .. })
                        || matches!(
                            ast.nodes[right.raw as usize],
                            Node::Identity | Node::Field { .. }
                        ))
                        && is_borrowed_obj_rhs_mismatch(ast, OwnedBinOp::Mul, *inner_r, input)?,
                ),
                _ => Ok(false),
            }
        }
        _ => Ok(false),
    }
}

/// Multiplies an owned `a` by a borrowed direct atom (`.Literal`, `.Var`, `.EnvVar`) without
/// cloning the atom.
pub(crate) fn mul_owned_direct(ast: &Ast, a: Value, id: NodeId) -> Result<Value, Fault> {
    let mut slot = a;
    let got = with_borrowed_atom(ast, id, &Value::Null, |rv| -> Result<_, Fault> {
        Ok(Some(value_mul_owned_borrowed(
            std::mem::replace(&mut slot, Value::Null),
            rv,
        )?))
    })
    .map_err(|e| match e {
        rt::OneOf2::A(e) => e,
        rt::OneOf2::B(e) => e,
    })?;
    match got {
        Some(res) => Ok(res),
        None => Err(runtime("internal: direct mul atom yielded empty")),
    }
}

/// Lazily records prior single-value `r_pool` entries once a chain needs `r_steps`.
pub(crate) fn backfill_pooled(r_steps: &mut Vec<OwnedRhs>, count: u64) {
    if r_steps.is_empty() {
        for i in 0..count {
            r_steps.push_grown(OwnedRhs::Pooled(Span {
                start: i,
                end: i + 1,
            }));
        }
    }
}

/// Whether `id` is a direct atom (`.Literal`, `.Var`, `.EnvVar`) holding a non-empty container
/// or non-SSO string or number (`> 23` bytes), so deferring it borrows instead of cloning.
pub(crate) fn is_heap_direct_rhs(ast: &Ast, id: NodeId) -> Result<bool, Fault> {
    if !matches!(
        ast.nodes[id.raw as usize],
        Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. }
    ) {
        return Ok(false);
    }
    // `with_borrowed_atom` returns `Option<Value>`; `.Some(.Null)` encodes `true`.
    Ok(matches!(
        with_borrowed_atom(
            ast,
            id,
            &Value::Null,
            |rv| -> Result<_, std::convert::Infallible> {
                let heap = match rv {
                    Value::Object(JsonObj { keys, .. }) => !keys.is_empty(),
                    Value::List(items) => !items.is_empty(),
                    Value::Str(value) => value.len() > 23,
                    Value::Number(value) => value.text.len() > 23,
                    Value::Null | Value::Bool(_) => false,
                };
                if heap {
                    Ok(Some(Value::Null))
                } else {
                    Ok(None)
                }
            }
        )
        .map_err(|e| match e {
            rt::OneOf2::A(e) => match e {},
            rt::OneOf2::B(e) => e,
        })?,
        Some(_)
    ))
}

/// Folds single-valued `.Add` or `.Mul` RHS steps inner-to-outer into `seed`, keeping `match op`
/// hoisted when `r_steps` is empty and borrowing deferred `.Mul` direct atoms via
/// [[mul_owned_direct]].
#[inline]
pub(crate) fn fold_single_bin_rhs(
    ast: &Ast,
    op: OwnedBinOp,
    seed: Value,
    r_pool: &mut Vec<Value>,
    r_steps: &[OwnedRhs],
) -> Result<Value, Fault> {
    let mut acc = seed;
    if r_steps.is_empty() {
        match op {
            OwnedBinOp::Add => {
                while !r_pool.is_empty() {
                    acc = value_add_owned(acc, r_pool.pop().expect("pop of an empty buffer"))?;
                }
            }
            OwnedBinOp::Mul => {
                while !r_pool.is_empty() {
                    acc = value_mul_owned(acc, r_pool.pop().expect("pop of an empty buffer"))?;
                }
            }
        }
        return Ok(acc);
    }
    // `all_single && !r_steps.is_empty()` only holds when a `.Mul` step pushed `.Direct`.
    let mut k = r_steps.len() as u64;
    while k > 0 {
        k -= 1;
        acc = match r_steps[k as usize] {
            OwnedRhs::Pooled(_) => {
                value_mul_owned(acc, r_pool.pop().expect("pop of an empty buffer"))?
            }
            OwnedRhs::Direct(id) => mul_owned_direct(ast, acc, id)?,
        };
    }
    Ok(acc)
}

/// Evaluates a left-nested `.Add` or `.Mul` chain against an owned `input` in O(1) call stack.
/// Right operands run outer-to-inner against borrowed `input` (matching jq's RHS-outer order and
/// returning early on `empty`), except on `.Mul` chains a heap-backed direct atom (`.Literal`,
/// `.Var`, `.EnvVar`) is deferred and merged or rejected while borrowed in [[fold_single_bin_rhs]].
/// `input` then moves into the base `left` once, and the fold loop combines inner-to-outer so
/// container appends and merges reuse buffers.
pub(crate) fn eval_bin_owned_into(
    ast: &mut Ast,
    op: OwnedBinOp,
    start: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut r_pool = Vec::new();
    let end_16__ = 'defer_16: {
        let mut r_steps: Vec<OwnedRhs> = Vec::new();
        let mut all_single = true;
        let mut cur = start;
        loop {
            let Node::Binary {
                op: node_op,
                left,
                right,
            } = ast.nodes[cur.raw as usize]
            else {
                break;
            };
            let same_op = match op {
                OwnedBinOp::Add => matches!(node_op, BinOp::Add),
                OwnedBinOp::Mul => matches!(node_op, BinOp::Mul),
            };
            if !same_op || matches!(ast.flow[cur.raw as usize], Flow::Product) {
                break;
            }
            let s = r_pool.len() as u64;
            if matches!(op, OwnedBinOp::Mul)
                && (match is_heap_direct_rhs(ast, right) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                })
            {
                backfill_pooled(&mut r_steps, s);
                r_steps.push_grown(OwnedRhs::Direct(right));
                cur = left;
                continue;
            }
            if let Err(err) = eval_into(ast, right, &input, &mut r_pool) {
                drop_value_iter(input);
                break 'defer_16 Err(err);
            }
            let e = r_pool.len() as u64;
            if e == s {
                drop_value_iter(input);
                break 'defer_16 Ok(());
            }
            if e - s != 1 || !r_steps.is_empty() {
                backfill_pooled(&mut r_steps, s);
                if e - s != 1 {
                    all_single = false;
                }
                r_steps.push_grown(OwnedRhs::Pooled(Span { start: s, end: e }));
            }
            cur = left;
        }
        if all_single && matches!(ast.nodes[cur.raw as usize], Node::Identity) {
            out.push_grown(
                match fold_single_bin_rhs(ast, op, input, &mut r_pool, &r_steps) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 Err(e),
                },
            );
            break 'defer_16 Ok(());
        }
        let mut lefts = Vec::new();
        let end_18__ = 'defer_18: {
            match eval_owned_into(ast, cur, input, &mut lefts) {
                Ok(v) => v,
                Err(e) => break 'defer_18 Err(e),
            };
            if lefts.is_empty() {
                break 'defer_18 Ok(());
            }
            if all_single && lefts.len() == 1 {
                out.push_grown(
                    match fold_single_bin_rhs(
                        ast,
                        op,
                        lefts.pop().expect("pop of an empty buffer"),
                        &mut r_pool,
                        &r_steps,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_18 Err(e),
                    },
                );
                break 'defer_18 Ok(());
            }
            // Defensive fallback matching eval_strict_chain_into if a non-.Product node yields >1 value.
            backfill_pooled(&mut r_steps, r_pool.len() as u64);
            let bin_op: BinOp = match op {
                OwnedBinOp::Add => BinOp::Add,
                OwnedBinOp::Mul => BinOp::Mul,
            };
            let mut k = r_steps.len() as u64;
            while k > 0 {
                k -= 1;
                let sp = match r_steps[k as usize] {
                    OwnedRhs::Pooled(span) => span,
                    OwnedRhs::Direct(id) => {
                        let s = r_pool.len() as u64;
                        r_pool.push_grown(match read_direct(ast, id) {
                            Ok(v) => v,
                            Err(e) => break 'defer_18 Err(e),
                        });
                        Span {
                            start: s,
                            end: s + 1,
                        }
                    }
                };
                if k == 0 {
                    match apply_strict_span_into(bin_op, &lefts, &r_pool, sp, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_18 Err(e),
                    };
                    break 'defer_18 Ok(());
                }
                let mut next = Vec::new();
                if let Err(err) = apply_strict_span_into(bin_op, &lefts, &r_pool, sp, &mut next) {
                    drain_buf_iter(&mut next);
                    break 'defer_18 Err(err);
                }
                drain_buf_iter(&mut lefts);
                lefts = next;
            }
            Ok(())
        };
        drain_buf_iter(&mut lefts);
        end_18__
    };
    drain_buf_iter(&mut r_pool);
    end_16__
}

/// Whether descending left through non-`.Product` `.Add`/`.Mul` nodes from `start` reaches `.`.
#[inline]
pub(crate) fn mul_chain_starts_at_dot(ast: &Ast, start: NodeId) -> bool {
    let mut cur = start;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Identity => return true,
            Node::Binary {
                op: BinOp::Add | BinOp::Mul,
                left,
                ..
            } if !matches!(ast.flow[cur.raw as usize], Flow::Product) => {
                cur = *left;
            }
            _ => return false,
        }
    }
}

pub(crate) fn eval_if_owned_into(
    ast: &mut Ast,
    start: NodeId,
    mut input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut cur: NodeId = start;
    loop {
        match ast.nodes[cur.raw as usize] {
            Node::If { cond, then, els }
                if !matches!(ast.flow[cur.raw as usize], Flow::Product) =>
            {
                let mut conds: Vec<Value> = Vec::new();
                let end_22__: rt::Flow<_, _, std::convert::Infallible, rt::Jump> = 'defer_22: {
                    rt::Flow::Value({
                        if let Err(err) = eval_into(ast, cond, &input, &mut conds) {
                            drop_value_iter(std::mem::replace(&mut input, Value::Null));
                            break 'defer_22 rt::Flow::Return(Err(err.clone()));
                        }
                        if conds.is_empty() {
                            drop_value_iter(std::mem::replace(&mut input, Value::Null));
                            break 'defer_22 rt::Flow::Return(Ok(()));
                        }
                        if conds.len() == 1 {
                            cur = if truthy(&conds[0]) { then } else { els };
                            break 'defer_22 rt::Flow::Loop(rt::Jump::Continue);
                        }
                        let last: u64 = conds.len() as u64 - 1;
                        for i in 0..last {
                            let branch: NodeId = if truthy(&conds[i as usize]) {
                                then
                            } else {
                                els
                            };
                            if let Err(err) = eval_into(ast, branch, &input, out) {
                                drop_value_iter(std::mem::replace(&mut input, Value::Null));
                                break 'defer_22 rt::Flow::Return(Err(err));
                            }
                        }
                        cur = if truthy(&conds[last as usize]) {
                            then
                        } else {
                            els
                        };
                    })
                };
                drain_buf_iter(&mut conds);
                match end_22__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                    rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                    rt::Flow::Loop(rt::Jump::Continue) => continue,
                }
            }
            _ => {
                eval_owned_into(ast, cur, input, out)?;
                return Ok(());
            }
        }
    }
}

pub(crate) fn eval_bind_owned_into(
    ast: &mut Ast,
    id: NodeId,
    expr: NodeId,
    pattern: &Pattern,
    body: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(ast.nodes[expr.raw as usize], Node::Identity)
        && let Pattern::Var(slot) = pattern
    {
        let prev = ast.cur;
        if !reads_dot_at(ast, body) {
            let frame = push_frame(ast, prev, single_var_frame_owned(*slot, input), Vec::new());
            let end_24__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_24: {
                match eval_owned_into(ast, body, Value::Null, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                };
                break 'defer_24 rt::Flow::Return(Ok(()));
            };
            pop_frame(ast, frame, prev);
            match end_24__ {
                rt::Flow::Return(v) => return v,
            }
        }
        let memo_mark: u64 = ast.bind_memo.len() as u64;
        let end_25__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_25: {
            let vars = bind_id_vars(ast, *slot, body, &input);
            let frame = push_frame(ast, prev, vars, Vec::new());
            let end_26__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_26: {
                match eval_owned_into(ast, body, input, out) {
                    Ok(v) => v,
                    Err(e) => break 'defer_26 rt::Flow::Return(Err(e)),
                };
                break 'defer_26 rt::Flow::Return(Ok(()));
            };
            pop_frame(ast, frame, prev);
            match end_26__ {
                rt::Flow::Return(v) => break 'defer_25 rt::Flow::Return(v),
            }
        };
        ast.bind_memo.truncate(memo_mark as usize);
        match end_25__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let Pattern::Var(slot) = pattern else {
        eval_limited_drop_owned(ast, id, input, out)?;
        return Ok(());
    };
    if multiple(&ast.flow, expr) {
        eval_limited_drop_owned(ast, id, input, out)?;
        return Ok(());
    }
    let mut vals: Vec<Value> = Vec::new();
    let end_27__ = 'defer_27: {
        if let Err(err) = eval_into(ast, expr, &input, &mut vals) {
            drop_value_iter(input);
            break 'defer_27 Err(err);
        }
        if vals.is_empty() {
            drop_value_iter(input);
            break 'defer_27 Ok(());
        }
        let prev = ast.cur;
        let frame = push_frame(
            ast,
            prev,
            single_var_frame_owned(*slot, vals.pop().expect("pop of an empty buffer")),
            Vec::new(),
        );
        let end_28__ = { eval_owned_into(ast, body, input, out) };
        pop_frame(ast, frame, prev);
        end_28__
    };
    drain_buf_iter(&mut vals);
    end_27__
}

pub(crate) fn eval_try_owned_into(
    ast: &mut Ast,
    id: NodeId,
    body: NodeId,
    handler: Option<NodeId>,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if multiple(&ast.flow, id) {
        eval_limited_drop_owned(ast, id, input, out)?;
        return Ok(());
    }
    let caught: Option<Str> = match 'try_29: {
        match eval_owned_into(ast, body, input, out) {
            Ok(v) => v,
            Err(e) => break 'try_29 Err(e),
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
    if let Some(err_msg) = &caught {
        let payload: Option<Value> = take_error_value(ast);
        if let Some(h) = handler {
            let arg: Value = match payload {
                Some(v) => v,
                None => Value::Str(rt::owned(&err_msg)),
            };
            eval_owned_into(ast, h, arg, out)?;
        } else if let Some(v) = payload {
            drop_value_iter(v);
        }
    };
    Ok(())
}

pub(crate) fn is_fused_count_step(ast: &Ast, id: NodeId) -> bool {
    match ast.nodes[id.raw as usize] {
        Node::Call {
            op: Builtin::Map,
            arg: Some(_),
        } => true,
        Node::Array(..) => true,
        _ => false,
    }
}

#[inline]
pub(crate) fn is_fused_pipe_pair(ast: &Ast, left: NodeId, right: NodeId) -> bool {
    (is_fused_count_step(ast, left) && is_length_call(ast, right))
        || is_fused_array_add(ast, left, right)
}

pub(crate) fn wants_owned_step(ast: &mut Ast, id: NodeId) -> bool {
    match &ast.nodes[id.raw as usize] {
        Node::Call {
            op: Builtin::Sort | Builtin::Unique | Builtin::Reverse | Builtin::Values,
            arg: None,
        } => true,
        Node::Call {
            op:
                Builtin::Map
                | Builtin::MapValues
                | Builtin::Walk
                | Builtin::SortBy
                | Builtin::UniqueBy
                | Builtin::GroupBy,
            arg: Some(_),
        } => true,
        Node::Assign { .. } | Node::Del(..) => true,
        Node::CallUser { .. } | Node::CallParam { .. } => true,
        Node::Bind { .. } | Node::If { .. } | Node::Try { .. } => true,
        Node::Object(..) | Node::Array(Some(_)) => true,
        Node::Binary { op: BinOp::Add, .. } => true,
        Node::Binary {
            op: BinOp::Mul,
            left,
            ..
        } => mul_chain_starts_at_dot(ast, *left),
        _ => false,
    }
}

/// Evaluates a pre-flattened reverse-order pipe chain against an owned input.
pub(crate) fn eval_pipe_steps_owned_into(
    ast: &mut Ast,
    steps: &[NodeId],
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if steps.is_empty() {
        out.push_grown(input);
        return Ok(());
    }
    if steps.len() == 1 {
        eval_owned_into(ast, steps[0], input, out)?;
        return Ok(());
    }
    let top: u64 = steps.len() as u64 - 1;
    if wants_owned_step(ast, steps[top as usize])
        && !(!ast.effects
            && is_fused_pipe_pair(ast, steps[top as usize], steps[(top - 1) as usize]))
    {
        let mut current: Vec<Value> = Vec::new();
        eval_owned_into(ast, steps[top as usize], input, &mut current)?;
        eval_pipe_tail(ast, steps, top - 1, current, out)?;
        return Ok(());
    }
    let err_opt: Option<Fault> = match 'try_30: {
        match eval_pipe_slice(ast, steps, top, 0, &input, out) {
            Ok(v) => v,
            Err(e) => break 'try_30 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    drop_value_iter(input);
    if let Some(err) = &err_opt {
        return Err(err.clone());
    };
    Ok(())
}

/// One node of the query, run against one owned input, answering every value it makes in order.
pub(crate) fn eval(ast: &mut Ast, id: NodeId, input: Value) -> Result<Vec<Value>, Fault> {
    let decoded = check_owned_depth_tracked(ast, input, MAX_TREE_DEPTH)?;
    let mut out: Vec<Value> = Vec::new();
    eval_owned_into(ast, id, decoded, &mut out)?;
    Ok(out)
}

/// A computed key is checked only once its value exists. For example,
/// `{(.): empty}` on null emits nothing, and the key never faults.
pub(crate) fn insert_field(row: &mut ObjAccum, key: &Value, value: Value) -> Result<(), Fault> {
    let Value::Str(name) = key else {
        return Err(runtime(&rt::text(&[
            &"Cannot use ",
            &describe(key),
            &" as object key",
        ])));
    };
    row.set(name, value);
    Ok(())
}

pub(crate) fn fixed_field(
    ast: &mut Ast,
    entry: &Entry,
    input: &Value,
    row: &mut ObjAccum,
) -> Result<bool, Fault> {
    if let Key::Name(text) = &entry.key
        && !multiple(&ast.flow, entry.value)
        && (row.keys.len() as u64) < OBJ_MAP_THRESHOLD
        && (row.keys.is_empty() || matches!(row.find_pos(text), None))
    {
        let before = row.values.len() as u64;
        eval_into(ast, entry.value, input, &mut row.values)?;
        if row.values.len() as u64 == before {
            return Ok(false);
        }
        row.keys.push_grown(rt::owned(&text));
        return Ok(true);
    }
    let mut key = Vec::new();
    if let Key::Expr(node) = &entry.key {
        eval_into(ast, *node, input, &mut key)?;
        if key.is_empty() {
            return Ok(false);
        }
    }
    let mut value = Vec::new();
    {
        let id = entry.value;
        eval_into(ast, id, input, &mut value)
    }?;
    if value.is_empty() {
        return Ok(false);
    }
    match &entry.key {
        Key::Name(text) => row.set(text, value.pop().expect("pop of an empty buffer")),
        Key::Expr(_) => insert_field(row, &key[0], value.pop().expect("pop of an empty buffer"))?,
    }
    Ok(true)
}

pub(crate) fn object_into(
    ast: &mut Ast,
    entries: &Vec<Entry>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut row = ObjAccum::new();
    if !entries.is_empty() {
        buf_reserve(&mut row.keys, entries.len() as u64);
        buf_reserve(&mut row.values, entries.len() as u64);
    }
    for entry in entries.iter() {
        if !fixed_field(ast, entry, input, &mut row)? {
            return Ok(());
        }
    }
    out.push_grown(guard_container_depth(ast, row.into_value(), 1)?);
    Ok(())
}

/// Moves `input` into the sole non-`input_free` entry value so `reduce ... ({}; {a: .})` stays
/// O(1) per step instead of cloning the growing accumulator.
pub(crate) fn object_owned_into(
    ast: &mut Ast,
    entries: &Vec<Entry>,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut uses_input = 0u64;
    for entry in entries.iter() {
        if let Key::Expr(node) = &entry.key
            && !input_free(ast, *node)
        {
            object_into(ast, entries, &input, out)?;
            return Ok(());
        }
        if !input_free(ast, entry.value) {
            uses_input += 1;
        }
    }
    if uses_input > 1 {
        object_into(ast, entries, &input, out)?;
        return Ok(());
    }
    let mut carried: Option<Value> = Some(input);
    let mut row = ObjAccum::new();
    if !entries.is_empty() {
        buf_reserve(&mut row.keys, entries.len() as u64);
        buf_reserve(&mut row.values, entries.len() as u64);
    }
    for entry in entries.iter() {
        let mut key = Vec::new();
        if let Key::Expr(node) = &entry.key {
            eval_into(ast, *node, &Value::Null, &mut key)?;
            if key.is_empty() {
                if let Some(rem) = carried {
                    drop_value_iter(rem);
                }
                return Ok(());
            }
        }
        let mut value = Vec::new();
        if input_free(ast, entry.value) {
            {
                let id = entry.value;
                eval_into(ast, id, &Value::Null, &mut value)
            }?;
        } else {
            let Some(owned_in) = carried else {
                return Err(runtime("internal: missing owned input"));
            };
            carried = None;
            {
                let id = entry.value;
                eval_owned_into(ast, id, owned_in, &mut value)
            }?;
        }
        if value.is_empty() {
            if let Some(rem) = carried {
                drop_value_iter(rem);
            }
            return Ok(());
        }
        match &entry.key {
            Key::Name(text) => row.set(text, value.pop().expect("pop of an empty buffer")),
            Key::Expr(_) => insert_field(
                &mut row,
                &key[0],
                value.pop().expect("pop of an empty buffer"),
            )?,
        }
    }
    if let Some(rem) = carried {
        drop_value_iter(rem);
    }
    out.push_grown(guard_container_depth(ast, row.into_value(), 1)?);
    Ok(())
}
