//! `apps/bjq/plan/flow.blood`.
use crate::*;

/// A product resumes the next operand for each answer, including when
/// the caller is collecting everything into an array.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Flow {
    Single,
    Generator,
    Product,
}

pub(crate) fn multiple(flow: &Vec<Flow>, id: NodeId) -> bool {
    !matches!(flow[id.raw as usize], Flow::Single)
}

pub(crate) fn generated_arg(flow: &Vec<Flow>, arg: Option<NodeId>) -> bool {
    matches!(arg, Some(id) if multiple(flow, id))
}

pub(crate) fn varying_field(flow: &Vec<Flow>, e: &Entry) -> bool {
    multiple(flow, e.value) || matches!(&e.key, Key::Expr(node) if multiple(flow, *node))
}

pub(crate) fn pattern_multiple(flow: &Vec<Flow>, pat: &Pattern) -> bool {
    match pat {
        Pattern::Var(..) => false,
        Pattern::Array(parts) => {
            for p in parts.iter() {
                if pattern_multiple(flow, p) {
                    return true;
                }
            }
            false
        }
        Pattern::Object(fields) => {
            for f in fields.iter() {
                if let Key::Expr(node) = &f.key
                    && multiple(flow, *node)
                {
                    return true;
                }
                if pattern_multiple(flow, &f.pat) {
                    return true;
                }
            }
            false
        }
        // `?//` retries downstream faults on later arms, so keep its continuation live.
        Pattern::Choice { .. } => true,
    }
}

pub(crate) fn math_pair(op: Builtin) -> bool {
    matches!(
        op,
        Builtin::Pow
            | Builtin::Atan2
            | Builtin::Hypot
            | Builtin::Fmax
            | Builtin::Fmin
            | Builtin::Fmod
            | Builtin::Jn
            | Builtin::Yn
            | Builtin::Ldexp
            | Builtin::Nextafter
            | Builtin::Nexttoward
            | Builtin::Scalb
            | Builtin::Scalbln
            | Builtin::Copysign
            | Builtin::Drem
            | Builtin::Remainder
            | Builtin::Fdim
    )
}

pub(crate) fn node_flow(node: &Node, nodes: &Vec<Node>, flow: &Vec<Flow>) -> Flow {
    let many = match node {
        Node::FreshLabel
        | Node::Identity
        | Node::Field { .. }
        | Node::Index { .. }
        | Node::Slice { .. }
        | Node::Literal(_)
        | Node::Var(_)
        | Node::EnvVar { .. }
        | Node::Array(_)
        | Node::Del(_) => false,
        Node::Call {
            op: Builtin::Range, ..
        }
        | Node::Call2 {
            op: Builtin::Range, ..
        }
        | Node::Call3 {
            op: Builtin::Range | Builtin::Fma,
            ..
        } => return Flow::Product,
        Node::Recurse
        | Node::Iterate(_)
        | Node::Comma { .. }
        | Node::Foreach { .. }
        | Node::CallUser { .. }
        | Node::CallParam { .. }
        | Node::Call3 { .. }
        | Node::Call4 { .. } => true,
        Node::Pipe { left, right } => multiple(flow, *left) || multiple(flow, *right),
        Node::Bind {
            expr,
            pattern,
            body,
        } => multiple(flow, *expr) || pattern_multiple(flow, pattern) || multiple(flow, *body),
        Node::If { cond, then, els } => {
            if multiple(flow, *cond) {
                return Flow::Product;
            }
            multiple(flow, *then) || multiple(flow, *els)
        }
        Node::Binary { op, left, right } => {
            let varied = multiple(flow, *left) || multiple(flow, *right);
            if varied && !matches!(*op, BinOp::Alt) {
                return Flow::Product;
            }
            varied
        }
        Node::Negate(operand) => {
            if multiple(flow, *operand) {
                return Flow::Product;
            }
            false
        }
        Node::Regex(call) => {
            if matches!(call.op, Builtin::Test | Builtin::Split) {
                multiple(flow, call.pattern) || generated_arg(flow, call.flags)
            } else {
                true
            }
        }
        Node::Call { op, arg } => {
            if matches!(
                *op,
                Builtin::Inputs
                    | Builtin::Tostream
                    | Builtin::Fromstream
                    | Builtin::TruncateStream
                    | Builtin::Repeat
                    | Builtin::Combinations
                    | Builtin::Recurse
                    | Builtin::RecurseDown
                    | Builtin::Paths
                    | Builtin::LeafPaths
                    | Builtin::Path
            ) {
                return Flow::Generator;
            }
            if !generated_arg(flow, *arg) {
                return Flow::Single;
            }
            if matches!(
                *op,
                Builtin::Select
                    | Builtin::Getpath
                    | Builtin::Delpaths
                    | Builtin::Join
                    | Builtin::Strptime
                    | Builtin::Strftime
                    | Builtin::Strflocaltime
                    | Builtin::Format
                    | Builtin::Has
                    | Builtin::In
                    | Builtin::Contains
                    | Builtin::Inside
                    | Builtin::Startswith
                    | Builtin::Endswith
                    | Builtin::Split
                    | Builtin::Ltrimstr
                    | Builtin::Rtrimstr
                    | Builtin::Trimstr
                    | Builtin::Nth
                    | Builtin::Bsearch
                    | Builtin::Indices
                    | Builtin::Index
                    | Builtin::Rindex
                    | Builtin::Flatten
            ) {
                return Flow::Product;
            }
            !matches!(
                *op,
                Builtin::First
                    | Builtin::Last
                    | Builtin::Isempty
                    | Builtin::Any
                    | Builtin::All
                    | Builtin::InStream
                    | Builtin::Add
                    | Builtin::Map
                    | Builtin::MapValues
                    | Builtin::MinBy
                    | Builtin::MaxBy
                    | Builtin::GroupBy
                    | Builtin::SortBy
                    | Builtin::UniqueBy
                    | Builtin::Debug
                    | Builtin::Error
                    | Builtin::HaltError
            )
        }
        Node::Call2 { op, a, b } => {
            if matches!(*op, Builtin::Setpath) || math_pair(*op) {
                if multiple(flow, *a) || multiple(flow, *b) {
                    return Flow::Product;
                }
                return Flow::Single;
            }
            if matches!(*op, Builtin::Limit | Builtin::Nth | Builtin::Skip) && multiple(flow, *a) {
                return Flow::Product;
            }
            !matches!(
                *op,
                Builtin::Any | Builtin::All | Builtin::InStream | Builtin::IndexStream
            )
        }
        Node::DynIndex { target, key, .. } => {
            if multiple(flow, *key) && matches!(nodes[target.raw as usize], Node::Identity) {
                return Flow::Product;
            }
            multiple(flow, *key) || multiple(flow, *target)
        }
        Node::DynSlice {
            target, from, to, ..
        } => multiple(flow, *target) || generated_arg(flow, *from) || generated_arg(flow, *to),
        Node::Assign { op, rhs, .. } => !matches!(*op, AssignOp::Update) && multiple(flow, *rhs),
        Node::Reduce { init, .. } => multiple(flow, *init),
        Node::Try { body, handler } => multiple(flow, *body) || generated_arg(flow, *handler),
        Node::Object(entries) => {
            for e in entries.iter() {
                if varying_field(flow, e) {
                    return Flow::Product;
                }
            }
            false
        }
    };
    if many { Flow::Generator } else { Flow::Single }
}

/// Most queries have no backwards edges: each node follows its operands
/// in the arena. A function's own body and its filter arguments can be
/// forward references. Propagate branching through those edges until no
/// new node can produce a second output. Single-result recursion then
/// uses a single call frame, not a suspended product at every level.
pub(crate) fn plan_flow(nodes: &Vec<Node>, funcs: &Vec<Func>) -> Vec<Flow> {
    let mut plan = Vec::with_capacity(nodes.len());
    let mut filters = Vec::with_capacity(funcs.len());
    for f in funcs.iter() {
        let mut flags: Vec<bool> = Vec::new();
        for i in 0..f.params.len() as u64 {
            flags.push_grown(false);
        }
        filters.push_grown(flags);
    }
    for node in nodes.iter() {
        plan.push_grown(Flow::Single);
    }
    loop {
        let mut changed = false;
        for i in 0..nodes.len() as u64 {
            let mode = match &nodes[i as usize] {
                Node::CallParam { func, slot, .. } => {
                    if filters[*func as usize][*slot as usize] {
                        Flow::Generator
                    } else {
                        Flow::Single
                    }
                }
                Node::CallUser { func, args, .. } => {
                    let mut many = multiple(&plan, funcs[*func as usize].body);
                    for j in 0..args.len() as u64 {
                        if !multiple(&plan, args[j as usize]) {
                            continue;
                        }
                        if matches!(
                            funcs[*func as usize].params[j as usize].kind,
                            ParamKind::Val(_)
                        ) {
                            many = true;
                        }
                        if !filters[*func as usize][j as usize] {
                            filters[*func as usize][j as usize] = true;
                            changed = true;
                        }
                    }
                    if many { Flow::Generator } else { Flow::Single }
                }
                other => node_flow(other, nodes, &plan),
            };
            if matches!(plan[i as usize], Flow::Single) && !matches!(mode, Flow::Single) {
                changed = true;
            }
            plan[i as usize] = mode;
        }
        if !changed || funcs.is_empty() {
            break;
        }
    }
    plan
}

pub(crate) fn negate(v: &Value) -> Result<Value, Fault> {
    let Value::Number(n) = v else {
        return Err(runtime(&rt::text(&[&describe(v), &" cannot be negated"])));
    };
    Ok(negated_number(&n.text))
}

pub(crate) fn product_stage(
    ast: &mut Ast,
    id: NodeId,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if ast.products >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    ast.products += 1;
    let slot = ast.binds.len() as u64;
    let end_10__ = 'defer_10: {
        if matches!(ast.nodes[id.raw as usize], Node::Object(_)) {
            match record_stage(ast, id, 0, ObjAccum::new(), input, conts, at, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_10 Err(e),
            };
            break 'defer_10 Ok(());
        }
        if let Node::DynIndex {
            target,
            key,
            optional,
        } = ast.nodes[id.raw as usize]
            && matches!(ast.nodes[target.raw as usize], Node::Identity)
        {
            if let Node::EnvVar {
                levels,
                slot: var_slot,
            } = ast.nodes[key.raw as usize]
            {
                let fr = frame_at(ast, levels);
                if var_slot >= ast.frames[fr as usize].vars.len() as u64 {
                    break 'defer_10 Err(runtime("internal: unbound variable"));
                }
                let hit: Value =
                    match subscript(input, &ast.frames[fr as usize].vars[var_slot as usize]) {
                        Ok(v) => v,
                        Err(err) => {
                            if optional {
                                break 'defer_10 Ok(());
                            } else {
                                break 'defer_10 Err(err);
                            }
                        }
                    };
                match eval_pipe_owned_limited(ast, conts, at, hit, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                };
                break 'defer_10 Ok(());
            }
        }
        // Walk the spine of a strict chain without recursing on each `+ 1`.
        // The right operands run from the outside in; the continuations apply
        // them in reverse order to each result from the base.
        let mut source = id;
        let mut steps: Vec<Cont> = Vec::new();
        while let Node::Binary { op, left, right } = ast.nodes[source.raw as usize]
            && !is_short_circuit_op(op)
            && !multiple(&ast.flow, right)
        {
            let mut one = Vec::new();
            match eval_into(ast, right, input, &mut one) {
                Ok(v) => v,
                Err(e) => break 'defer_10 Err(e),
            };
            if one.is_empty() {
                break 'defer_10 Ok(());
            }
            let rhs = ast.binds.len() as u64;
            ast.binds
                .push_grown(one.pop().expect("pop of an empty buffer"));
            steps.push_grown(Cont {
                id: source,
                env: ast.cur,
                kind: ContKind::Combine { slot, rhs },
            });
            source = left;
        }
        if !steps.is_empty() {
            steps.reverse();
            for j in at..conts.len() as u64 {
                steps.push_grown(conts[j as usize]);
            }
            match eval_stage_limited(ast, source, &steps, 0, input, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'defer_10 Err(e),
            };
            break 'defer_10 Ok(());
        }
        let argument = match &ast.nodes[id.raw as usize] {
            Node::Negate(operand) => *operand,
            Node::DynIndex { key, .. } => *key,
            Node::Binary { op, left, right } => {
                if is_short_circuit_op(*op) {
                    *left
                } else {
                    *right
                }
            }
            Node::If { cond, .. } => *cond,
            Node::Regex(call) => first_regex_operand(*call),
            Node::Call {
                arg: Some(expr), ..
            } => *expr,
            Node::Call2 { op, a, b } => {
                if matches!(
                    *op,
                    Builtin::Limit | Builtin::Nth | Builtin::Skip | Builtin::Range
                ) {
                    *a
                } else {
                    *b
                }
            }
            Node::Call3 { op, a, c, .. } => {
                if matches!(*op, Builtin::Range) {
                    *a
                } else {
                    *c
                }
            }
            _ => break 'defer_10 Err(runtime("internal: invalid generator operand")),
        };
        if !matches!(
            ast.nodes[id.raw as usize],
            Node::Call {
                op: Builtin::Range,
                ..
            } | Node::Negate(_)
        ) {
            ast.binds.push_grown(clone_value(input));
        }
        let next = conts_prefix(
            Cont {
                id,
                env: ast.cur,
                kind: ContKind::Argument(slot),
            },
            conts,
            at,
        );
        eval_stage_limited(ast, argument, &next, 0, input, stop, sink)
    };
    {
        truncate_vec_values_iter(&mut ast.binds, slot);
        ast.products -= 1;
    }
    end_10__
}

/// Continue after a right operand (or a condition) succeeds. The original
/// input is independent of the temporary generator frames active here.
pub(crate) fn apply_argument(
    ast: &mut Ast,
    id: NodeId,
    slot: u64,
    arg: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let result: Value = match ast.nodes[id.raw as usize] {
        Node::Negate(_) => negate(&arg)?,
        Node::If { then, els, .. } => {
            let branch = if truthy(&arg) { then } else { els };
            let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
            let failed: Option<Fault> = match 'try_13: {
                match eval_stage_limited(ast, branch, conts, at, &v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err.clone()),
            };
            ast.binds[slot as usize] = v;
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            return Ok(());
        }
        Node::DynIndex { optional, .. } => match subscript(&ast.binds[slot as usize], &arg) {
            Ok(v) => v,
            Err(err) => {
                if optional {
                    return Ok(());
                } else {
                    return Err(err);
                }
            }
        },
        Node::Binary {
            op: BinOp::And | BinOp::Or,
            right,
            ..
        } => {
            let yes = truthy(&arg);
            if yes
                == (matches!(
                    ast.nodes[id.raw as usize],
                    Node::Binary { op: BinOp::Or, .. }
                ))
            {
                Value::Bool(yes)
            } else {
                let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
                let next = conts_prefix(
                    Cont {
                        id,
                        env: ast.cur,
                        kind: ContKind::Truth,
                    },
                    conts,
                    at,
                );
                let failed: Option<Fault> = match 'try_14: {
                    match eval_stage_limited(ast, right, &next, 0, &v, stop, sink) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(err) => Some(err.clone()),
                };
                ast.binds[slot as usize] = v;
                if let Some(err) = &failed {
                    return Err(err.clone());
                }
                return Ok(());
            }
        }
        Node::Regex(call) => {
            regex_operand(ast, id, call, slot, arg, conts, at, stop, sink)?;
            return Ok(());
        }
        Node::Call {
            op: Builtin::Range, ..
        } => {
            let _ = range_bound(&arg)?;
            emit_range(
                ast,
                &num_value(0),
                &arg,
                &num_value(1),
                conts,
                at,
                stop,
                sink,
            )?;
            return Ok(());
        }
        Node::Call2 {
            op: Builtin::Nth,
            b,
            ..
        } => {
            let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
            let mut one = Vec::new();
            let failed: Option<Fault> = match 'try_15: {
                match nth_item(ast, &arg, b, &input, &mut one) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err.clone()),
            };
            ast.binds[slot as usize] = input;
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            if one.is_empty() {
                return Ok(());
            }
            one.pop().expect("pop of an empty buffer")
        }
        Node::Call2 {
            op: Builtin::Range,
            b,
            ..
        }
        | Node::Call3 { b, .. } => {
            let first = ast.binds.len() as u64;
            ast.binds.push_grown(arg);
            let end_16__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_16: {
                let kind = ContKind::Second { slot, first };
                let next = conts_prefix(
                    Cont {
                        id,
                        env: ast.cur,
                        kind,
                    },
                    conts,
                    at,
                );
                let v = clone_value(&ast.binds[slot as usize]);
                match eval_stage_limited(ast, b, &next, 0, &v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_16 rt::Flow::Return(Err(e)),
                };
                break 'defer_16 rt::Flow::Return(Ok(()));
            };
            truncate_vec_values_iter(&mut ast.binds, first);
            match end_16__ {
                rt::Flow::Return(v) => return v,
            }
        }
        Node::Call2 {
            op: Builtin::Limit,
            b,
            ..
        } => {
            let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
            let failed: Option<Fault> = match 'try_17: {
                match take_count(ast, &arg, b, &v, conts, at, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err.clone()),
            };
            ast.binds[slot as usize] = v;
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            return Ok(());
        }
        Node::Call2 {
            op: Builtin::Skip,
            b,
            ..
        } => {
            let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
            let failed: Option<Fault> = match 'try_18: {
                match skip_count(ast, &arg, b, &v, conts, at, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err.clone()),
            };
            ast.binds[slot as usize] = v;
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            return Ok(());
        }
        Node::Call2 { a: left, .. } | Node::Binary { left, .. } => {
            let rhs = ast.binds.len() as u64;
            ast.binds.push_grown(arg);
            let end_19__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_19: {
                let v = clone_value(&ast.binds[slot as usize]);
                let next = conts_prefix(
                    Cont {
                        id,
                        env: ast.cur,
                        kind: ContKind::Combine { slot, rhs },
                    },
                    conts,
                    at,
                );
                match eval_stage_limited(ast, left, &next, 0, &v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 rt::Flow::Return(Err(e)),
                };
                break 'defer_19 rt::Flow::Return(Ok(()));
            };
            truncate_vec_values_iter(&mut ast.binds, rhs);
            match end_19__ {
                rt::Flow::Return(v) => return v,
            }
        }
        Node::Call {
            op: Builtin::Select,
            ..
        } => {
            if !truthy(&arg) {
                return Ok(());
            }
            let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
            let failed: Option<Fault> = match 'try_20: {
                match eval_pipe_limited(ast, conts, at, &v, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(err) => Some(err.clone()),
            };
            ast.binds[slot as usize] = v;
            if let Some(err) = &failed {
                return Err(err.clone());
            }
            return Ok(());
        }
        Node::Call { op, .. } => apply_one(op, &ast.binds[slot as usize], &arg)?,
        _ => return Err(runtime("internal: invalid generator continuation")),
    };
    eval_pipe_owned_limited(ast, conts, at, result, stop, sink)
}

/// `range(a;b;c)` nests a, b, c. Native functions like `fma(a;b;c)`
/// run in the opposite order. Each operand starts only when the preceding
/// one yields a value, so an empty operand skips the rest entirely.
pub(crate) fn second_argument(
    ast: &mut Ast,
    id: NodeId,
    slot: u64,
    first: u64,
    arg: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if let Node::Regex(call) = ast.nodes[id.raw as usize] {
        let input = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
        let prev = std::mem::replace(&mut ast.binds[first as usize], Value::Null);
        let failed: Option<Fault> = match 'try_21: {
            if match_form(call.op) {
                match regex_run(ast, call, &input, &arg, &prev, conts, at, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
            } else {
                match regex_run(ast, call, &input, &prev, &arg, conts, at, stop, sink) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
            }
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        ast.binds[first as usize] = prev;
        ast.binds[slot as usize] = input;
        if let Some(err) = &failed {
            return Err(err.clone());
        }
        return Ok(());
    }
    let Node::Call3 { op, a, c, .. } = ast.nodes[id.raw as usize] else {
        let start = clone_value(&ast.binds[first as usize]);
        let _ = range_bound(&start)?;
        let _ = range_bound(&arg)?;
        emit_range(ast, &start, &arg, &num_value(1), conts, at, stop, sink)?;
        return Ok(());
    };
    let last = if matches!(op, Builtin::Range) { c } else { a };
    let second = ast.binds.len() as u64;
    ast.binds.push_grown(arg);
    let end_22__ = 'defer_22: {
        let kind = ContKind::Third { first, second };
        let next = conts_prefix(
            Cont {
                id,
                env: ast.cur,
                kind,
            },
            conts,
            at,
        );
        let v = std::mem::replace(&mut ast.binds[slot as usize], Value::Null);
        let failed: Option<Fault> = match 'try_23: {
            match eval_stage_limited(ast, last, &next, 0, &v, stop, sink) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        ast.binds[slot as usize] = v;
        if let Some(err) = &failed {
            break 'defer_22 Err(err.clone());
        };
        Ok(())
    };
    truncate_vec_values_iter(&mut ast.binds, second);
    end_22__
}

pub(crate) fn combine_value(
    ast: &mut Ast,
    id: NodeId,
    slot: u64,
    left: &Value,
    rhs: u64,
) -> Result<Value, Fault> {
    match ast.nodes[id.raw as usize] {
        Node::Binary { op, .. } => binary(op, left, &ast.binds[rhs as usize]),
        Node::Call2 {
            op: Builtin::Setpath,
            ..
        } => {
            let res = set_path_value(&ast.binds[slot as usize], left, &ast.binds[rhs as usize])?;
            // SAFETY: nothing here changes `binds`.
            observe_setpath_depth(
                ast,
                unsafe { rt::held(&ast.binds[slot as usize]) },
                left,
                unsafe { rt::held(&ast.binds[rhs as usize]) },
            );
            Ok(res)
        }
        Node::Call2 { op, .. } => math_value(op, left, &ast.binds[rhs as usize]),
        _ => Err(runtime("internal: invalid binary continuation")),
    }
}

/// Build fixed fields directly. Only a field that can branch needs to
/// snapshot its prefix while its key or its value runs.
pub(crate) fn record_stage(
    ast: &mut Ast,
    id: NodeId,
    start: u64,
    mut row: ObjAccum,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    if ast.products >= ast.max_depth {
        return Err(runtime("recursion limit exceeded"));
    }
    ast.products += 1;
    let end_24__ = 'defer_24: {
        // SAFETY: nothing here changes `nodes`.
        let Node::Object(entries) = (unsafe { rt::held(&ast.nodes[id.raw as usize]) }) else {
            break 'defer_24 Ok(());
        };
        for i in start..entries.len() as u64 {
            let e = &entries[i as usize];
            if !varying_field(&ast.flow, e) {
                if !(match fixed_field(ast, e, input, &mut row) {
                    Ok(v) => v,
                    Err(e) => break 'defer_24 Err(e),
                }) {
                    break 'defer_24 Ok(());
                }
                continue;
            }
            let slot = ast.binds.len() as u64;
            ast.binds.push_grown(clone_value(input));
            ast.binds.push_grown(row.into_value());
            let end_26__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_26: {
                let key = ContKind::RecordKey { slot, entry: i };
                match &e.key {
                    Key::Name(text) => match record_key(
                        ast,
                        id,
                        slot,
                        i,
                        Value::Str(rt::owned(&text)),
                        conts,
                        at,
                        stop,
                        sink,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_26 rt::Flow::Return(Err(e)),
                    },
                    Key::Expr(node) => {
                        let next = conts_prefix(
                            Cont {
                                id,
                                env: ast.cur,
                                kind: key,
                            },
                            conts,
                            at,
                        );
                        match eval_stage_limited(ast, *node, &next, 0, input, stop, sink) {
                            Ok(v) => v,
                            Err(e) => break 'defer_26 rt::Flow::Return(Err(e)),
                        };
                    }
                }
                break 'defer_26 rt::Flow::Return(Ok(()));
            };
            truncate_vec_values_iter(&mut ast.binds, slot);
            match end_26__ {
                rt::Flow::Return(v) => break 'defer_24 v,
            }
        }
        let value = match guard_container_depth(ast, row.into_value(), 1) {
            Ok(v) => v,
            Err(e) => break 'defer_24 Err(e),
        };
        eval_pipe_owned_limited(ast, conts, at, value, stop, sink)
    };
    ast.products -= 1;
    end_24__
}

pub(crate) fn record_key(
    ast: &mut Ast,
    id: NodeId,
    slot: u64,
    entry: u64,
    name: Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    // SAFETY: nothing here changes `nodes`.
    let Node::Object(entries) = (unsafe { rt::held(&ast.nodes[id.raw as usize]) }) else {
        return Ok(());
    };
    let expr = entries[entry as usize].value;
    let key = ast.binds.len() as u64;
    ast.binds.push_grown(name);
    let end_27__ = {
        let input = clone_value(&ast.binds[slot as usize]);
        let next = conts_prefix(
            Cont {
                id,
                env: ast.cur,
                kind: ContKind::RecordValue { slot, entry, key },
            },
            conts,
            at,
        );
        eval_stage_limited(ast, expr, &next, 0, &input, stop, sink)
    };
    truncate_vec_values_iter(&mut ast.binds, key);
    end_27__
}
