//! `apps/bjq/paths/assign.blood`.
use crate::*;

/// `=`, `|=` and `op=`: every value the right side makes updates every path the left side names.
/// `|=` keeps the first value of each update and deletes a path whose update is empty; the rest
/// set all paths of one result at once, so `(.a,.b) += 1` bumps both.
pub(crate) fn eval_assign_into(
    ast: &mut Ast,
    path: NodeId,
    op: AssignOp,
    rhs: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(op, AssignOp::Update) {
        let mut prefix: Vec<PathStep> = Vec::new();
        let mut paths: Vec<Path> = Vec::new();
        paths_into(ast, path, input, &mut prefix, &mut paths)?;
        // Writes happen in the order the paths were written, each reading the value the one
        // before it left (`(.a, .a.b) |= null` nests); a path whose update is `empty` is
        // removed only at the end, from the end of each array, so it cannot renumber a path
        // that another update still names (`[1,2,3] | (.[0],.[1]) |= empty` is `[3]`).
        let mut base: Value = clone_value(input);
        let mut dels: Vec<Path> = Vec::new();
        let mut k: u64 = 0;
        while k < paths.len() as u64 {
            let cur: Value = path_value(&base, &paths[k as usize].steps, 0)?;
            let mut updates: Vec<Value> = Vec::new();
            eval_limited_buf(ast, rhs, &cur, Some(1), &mut updates)?;
            if updates.is_empty() {
                dels.push_grown(Path {
                    steps: rt::clone_vec(&paths[k as usize].steps),
                });
            } else {
                base = path_set(base, &paths[k as usize].steps, 0, clone_value(&updates[0]))?;
            }
            k = k + 1;
        }
        base = delete_paths(base, dels)?;
        observe_value_depth(ast, &base);
        out.push_grown(base);
        return Ok(());
    }
    // `=` and `op=` read their right side before naming a path, so `5 | .a = empty` makes no
    // output at all instead of failing to index 5 (jq 1.7). `|=` must read the path first: its
    // right side runs on each old value.
    let mut values: Vec<Value> = Vec::new();
    let end_2__ = {
        let mut held = eval_held(ast, rhs, input, &mut values);
        let end_3__ = 'defer_3: {
            for i in 0..values.len() as u64 {
                let built = match assign_value(ast, path, op, input, &values[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 Err(e),
                };
                observe_value_depth(ast, &built);
                out.push_grown(built);
            }
            raise_held(ast, &mut held)
        };
        drop_held_fault(&mut held);
        end_3__
    };
    drain_buf_iter(&mut values);
    end_2__
}

/// One assignment result. The paths are a filter too: evaluate it once for
/// each right-hand value and against the original input each time.
pub(crate) fn assign_value(
    ast: &mut Ast,
    path: NodeId,
    op: AssignOp,
    input: &Value,
    rv: &Value,
) -> Result<Value, Fault> {
    let mut prefix: Vec<PathStep> = Vec::new();
    let mut paths: Vec<Path> = Vec::new();
    paths_into(ast, path, input, &mut prefix, &mut paths)?;
    let binop = assign_binop(op);
    let mut base: Value = clone_value(input);
    let mut k: u64 = 0;
    while k < paths.len() as u64 {
        base = if matches!(op, AssignOp::Set) {
            set_one(base, &paths[k as usize].steps, rv)?
        } else if matches!(op, AssignOp::Alt) {
            let cur: Value = path_value(&base, &paths[k as usize].steps, 0)?;
            if truthy(&cur) {
                base.clone()
            } else {
                set_one(base, &paths[k as usize].steps, rv)?
            }
        } else {
            let cur: Value = path_value(&base, &paths[k as usize].steps, 0)?;
            let nv: Value = binary(binop, &cur, rv)?;
            path_set(base, &paths[k as usize].steps, 0, nv)?
        };
        k = k + 1;
    }
    Ok(base)
}

/// `base` with the path set to `rv`, which every path of one result shares.
pub(crate) fn set_one(base: Value, steps: &[PathStep], rv: &Value) -> Result<Value, Fault> {
    path_set(base, steps, 0, clone_value(rv))
}

/// The carried state of one active `reduce` or `foreach` fold.
/// Sitting in a one-slot buffer lets each iteration move the owned `Value` out into the update
/// and move the resulting `Value` back (`Value.Object(JsonObj)` carries its own `buf<u32>` hash
/// index and moves in O(1) with zero buffer retains).
#[derive(Debug)]
pub struct Fold {
    pub steps: u64,
    pub acc_ub: u64,
    pub value: Vec<Value>,
    pub scratch: Vec<Value>,
}

impl Fold {
    /// The initial accumulator is a separate owned root. Its bound must include
    /// the document's existing depth before a fold starts adding containers.
    pub fn new(init: Value) -> Result<Fold, Fault> {
        let (value, depth) = check_owned_depth_measured(init, MAX_TREE_DEPTH)?;
        Ok(Fold {
            acc_ub: depth,
            value: vec![value],
            scratch: Vec::new(),
            steps: 0,
        })
    }
}

impl Fold {
    pub fn take_value(&mut self) -> Value {
        self.value.pop().expect("pop of an empty buffer")
    }
}

impl Fold {
    pub fn take_scratch(&mut self) -> Vec<Value> {
        let s = std::mem::take(&mut self.scratch);
        self.scratch = Vec::new();
        s
    }
}

impl Fold {
    pub fn put_scratch(&mut self, s: Vec<Value>) {
        self.scratch = s;
    }
}

impl Fold {
    pub fn drain_iter(&mut self) {
        while !self.value.is_empty() {
            drop_value_iter(self.value.pop().expect("pop of an empty buffer"));
        }
        while !self.scratch.is_empty() {
            drop_value_iter(self.scratch.pop().expect("pop of an empty buffer"));
        }
    }
}

impl Fold {
    pub fn put_value(&mut self, v: Value) {
        self.steps += 1;
        self.value.push_grown(v);
    }
}

impl Fold {
    pub fn set_value(&mut self, v: Value) {
        while !self.value.is_empty() {
            drop_value_iter(self.value.pop().expect("pop of an empty buffer"));
        }
        self.steps += 1;
        self.value.push_grown(v);
    }
}

/// Fast root-member writer moving an owned key name directly into the object on insertion.
/// Fast 2-level `.outer[key] op= rhs` writer when both levels are objects, avoiding per-step
/// `OwnedPlan` and `WriteFrame` allocations on hot nested dictionary folds.
pub(crate) fn write_owned_nested_key_owned(
    ast: &mut Ast,
    outer_name: &str,
    key_str: Str,
    op: AssignOp,
    rhs: NodeId,
    rv: Value,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut outer_acc = take_object_accum(v);
    let outer_pos = outer_acc.find_pos(outer_name);
    let inner_v = match outer_pos {
        Some(p) => take_slot(&mut outer_acc.values, p),
        None => Value::Null,
    };
    let had_inner_obj = matches!(inner_v, Value::Object(_));
    let mut inner_acc = take_object_accum(inner_v);
    let inner_pos = inner_acc.find_pos(&key_str);
    let current = match inner_pos {
        Some(ip) => take_slot(&mut inner_acc.values, ip),
        None => Value::Null,
    };
    let replacement = match updated_one_owned_rv(ast, op, rhs, rv, current) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(inner_acc.into_value());
            drop_value_iter(outer_acc.into_value());
            return Err(err.clone());
        }
    };
    match replacement {
        Some(rep) => {
            let checked = match graft_depth_guard(ast, rep, 2) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(inner_acc.into_value());
                    drop_value_iter(outer_acc.into_value());
                    return Err(err);
                }
            };
            match inner_pos {
                Some(ip) => put_slot(&mut inner_acc.values, ip, checked),
                None => inner_acc.push_unique_owned(key_str, checked),
            }
            let built_inner = inner_acc.into_value();
            match outer_pos {
                Some(op_idx) => put_slot(&mut outer_acc.values, op_idx, built_inner),
                None => outer_acc.push_unique_owned(rt::owned(&outer_name), built_inner),
            }
        }
        None => {
            if let Some(ip) = inner_pos {
                close_gap(&mut inner_acc.values, ip);
                let ks = inner_acc.keys;
                inner_acc.keys = without_name(ks, ip);
                inner_acc.rebuild_index();
            }
            if let Some(op_idx) = outer_pos {
                if had_inner_obj {
                    put_slot(&mut outer_acc.values, op_idx, inner_acc.into_value());
                } else {
                    drop_value_iter(inner_acc.into_value());
                    put_slot(&mut outer_acc.values, op_idx, Value::Null);
                }
            } else {
                drop_value_iter(inner_acc.into_value());
            }
        }
    }
    if 2 > ast.max_depth_ub {
        ast.max_depth_ub = 2;
    }
    out.push_grown(outer_acc.into_value());
    Ok(())
}

pub(crate) fn write_owned_root_key_owned(
    ast: &mut Ast,
    name: Str,
    op: AssignOp,
    rhs: NodeId,
    rv: Value,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut acc = take_object_accum(v);
    let pos = acc.find_pos(&name);
    let current = match pos {
        Some(p) => take_slot(&mut acc.values, p),
        None => Value::Null,
    };
    let replacement = match updated_one_owned_rv(ast, op, rhs, rv, current) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(acc.into_value());
            return Err(err.clone());
        }
    };
    match replacement {
        Some(rep) => {
            let checked = match graft_depth_guard(ast, rep, 1) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(acc.into_value());
                    return Err(err);
                }
            };
            match pos {
                Some(p) => put_slot(&mut acc.values, p, checked),
                None => acc.push_unique_owned(name, checked),
            }
        }
        None => {
            if let Some(p) = pos {
                close_gap(&mut acc.values, p);
                let ks = acc.keys;
                acc.keys = without_name(ks, p);
                acc.rebuild_index();
            }
        }
    }
    if 1 > ast.max_depth_ub {
        ast.max_depth_ub = 1;
    }
    out.push_grown(acc.into_value());
    Ok(())
}

/// Fast root-member writer avoiding `WriteFrame` allocation when updating a single top-level key.
pub(crate) fn write_owned_root_key(
    ast: &mut Ast,
    name: &str,
    op: AssignOp,
    rhs: NodeId,
    rv: Value,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    write_owned_root_key_owned(ast, rt::owned(&name), op, rhs, rv, v, out)
}

pub(crate) fn drop_write_frames_iter(frames: &mut Vec<WriteFrame>) {
    while !frames.is_empty() {
        let f = frames.pop().expect("pop of an empty buffer");
        match f {
            WriteFrame::Member(mf) => drop_value_iter(mf.acc.into_value()),
            WriteFrame::Element(ef) => drop_value_iter(list_of(ef.items)),
            WriteFrame::Slice(sf) => drop_value_iter(list_of(sf.items)),
        }
    }
}

pub(crate) fn write_owned_slot(
    ast: &mut Ast,
    steps: &[PathStep],
    iterate: bool,
    op: AssignOp,
    rhs: NodeId,
    rv: Value,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !iterate
        && steps.len() == 1
        && matches!(v, Value::Object(_))
        && let PathStep::Key(name) = &steps[0]
    {
        write_owned_root_key(ast, name, op, rhs, rv, v, out)?;
        return Ok(());
    }
    let mut frames = Vec::new();
    let end_10__ = 'defer_10: {
        let current = match take_path(v, steps, &mut frames, LeafEdit::Replace) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(rv);
                break 'defer_10 Err(err.clone());
            }
        };
        let replacement: Option<Value> = if iterate {
            if let Err(err) = fail_iterate(&current) {
                drop_value_iter(current);
                drop_value_iter(rv);
                break 'defer_10 Err(err.clone());
            }
            let mut made = Vec::new();
            if let Err(err) = update_all_owned(ast, op, rhs, &rv, current, &mut made) {
                drop_value_iter(rv);
                drain_buf_iter(&mut made);
                break 'defer_10 Err(err);
            }
            drop_value_iter(rv);
            Some(made.pop().expect("pop of an empty buffer"))
        } else {
            match updated_one_owned_rv(ast, op, rhs, rv, current) {
                Ok(v) => v,
                Err(e) => break 'defer_10 Err(e),
            }
        };
        let eff_steps = if iterate {
            steps.len() as u64
        } else if !steps.is_empty() && matches!(steps[steps.len() - 1], PathStep::Range { .. }) {
            steps.len() as u64 - 1
        } else {
            steps.len() as u64
        };
        let checked: Option<Value> = match replacement {
            Some(rep) => Some(match graft_depth_guard(ast, rep, eff_steps) {
                Ok(v) => v,
                Err(e) => break 'defer_10 Err(e),
            }),
            None => None,
        };
        let rebuilt = match restore_path(steps, &mut frames, checked) {
            Ok(v) => v,
            Err(e) => break 'defer_10 Err(e),
        };
        if eff_steps > ast.max_depth_ub {
            ast.max_depth_ub = eff_steps;
        }
        out.push_grown(rebuilt);
        Ok(())
    };
    drop_write_frames_iter(&mut frames);
    end_10__
}

/// Applies pre-enumerated `paths` (count > 1) directly onto owned `base` without re-evaluating
/// `paths_into` or cloning `base` up front.
pub(crate) fn apply_multi_paths_owned(
    ast: &mut Ast,
    paths: Vec<Path>,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    base_in: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let ps = paths;
    let mut base: Value = base_in;
    if matches!(op, AssignOp::Update) {
        let mut dels: Vec<Path> = Vec::new();
        let mut k: u64 = 0;
        while k < ps.len() as u64 {
            let cur: Value = path_value(&base, &ps[k as usize].steps, 0)?;
            let mut updates: Vec<Value> = Vec::new();
            eval_limited_buf(ast, rhs, &cur, Some(1), &mut updates)?;
            if updates.is_empty() {
                dels.push_grown(Path {
                    steps: rt::clone_vec(&ps[k as usize].steps),
                });
            } else {
                base = path_set(
                    base,
                    &ps[k as usize].steps,
                    0,
                    updates.pop().expect("pop of an empty buffer"),
                )?;
            }
            k = k + 1;
        }
        base = delete_paths(base, dels)?;
        observe_value_depth(ast, &base);
        out.push_grown(base);
        return Ok(());
    }
    let binop = assign_binop(op);
    let mut k: u64 = 0;
    while k < ps.len() as u64 {
        base = if matches!(op, AssignOp::Set) {
            set_one(base, &ps[k as usize].steps, rv)?
        } else if matches!(op, AssignOp::Alt) {
            let cur: Value = path_value(&base, &ps[k as usize].steps, 0)?;
            if truthy(&cur) {
                base
            } else {
                set_one(base, &ps[k as usize].steps, rv)?
            }
        } else {
            let cur: Value = path_value(&base, &ps[k as usize].steps, 0)?;
            let nv: Value = binary(binop, &cur, rv)?;
            path_set(base, &ps[k as usize].steps, 0, nv)?
        };
        k = k + 1;
    }
    observe_value_depth(ast, &base);
    out.push_grown(base);
    Ok(())
}

/// `=`, `|=` and `op=` on an owned `Value`: every object inside `input` carries its own
/// `buf<u32>` hash index, so root, nested, static, dynamic, and user-defined path updates
/// all mutate `input` in place with O(1) member lookups and zero document clones.
pub(crate) fn try_eval_key_str(ast: &Ast, key: NodeId) -> Option<Str> {
    match &ast.nodes[key.raw as usize] {
        Node::Literal(Value::Str(s)) => Some(rt::owned(&s)),
        Node::Var(index) => match &ast.vars[*index as usize].value {
            Value::Str(s) => Some(rt::owned(&s)),
            _ => None,
        },
        Node::EnvVar { .. } | Node::CallParam { .. } => {
            if let Some(loc) = resolve_env_var_ref(ast, key) {
                let (fr, slot) = loc;
                if let Value::Str(s) = &ast.frames[fr as usize].vars[slot as usize] {
                    return Some(rt::owned(&s));
                }
            }
            None
        }
        Node::Binary {
            op: BinOp::Add,
            left,
            right,
        } => {
            if let Node::Literal(Value::Str(prefix_s)) = &ast.nodes[left.raw as usize]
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
                let Some(loc) = resolve_env_var_ref(ast, *inner_l) else {
                    return None;
                };
                let (fr, slot) = loc;
                return Some(format_prefixed_value_str(
                    prefix_s,
                    &ast.frames[fr as usize].vars[slot as usize],
                ));
            }
            None
        }
        _ => None,
    }
}

pub(crate) fn read_direct(ast: &Ast, rhs: NodeId) -> Result<Value, Fault> {
    match &ast.nodes[rhs.raw as usize] {
        Node::Literal(value) => Ok(clone_value(value)),
        Node::Var(index) => Ok(clone_value(&ast.vars[*index as usize].value)),
        Node::EnvVar { levels, slot } => {
            let fr = frame_at(ast, *levels);
            if *slot >= ast.frames[fr as usize].vars.len() as u64 {
                return Err(runtime("internal: unbound variable"));
            }
            Ok(clone_value(&ast.frames[fr as usize].vars[*slot as usize]))
        }
        _ => Err(runtime("internal: expected a literal or variable")),
    }
}

pub(crate) fn take_direct_or_rv(
    ast: &Ast,
    rhs: NodeId,
    rv: &mut Vec<Value>,
) -> Result<Value, Fault> {
    if matches!(
        ast.nodes[rhs.raw as usize],
        Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. }
    ) {
        read_direct(ast, rhs)
    } else {
        Ok(rv.pop().expect("pop of an empty buffer"))
    }
}

pub(crate) fn eval_assign_owned_into(
    ast: &mut Ast,
    path: NodeId,
    op: AssignOp,
    rhs: NodeId,
    mut input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut rv: Vec<Value> = Vec::new();
    let end_13__ = 'defer_13: {
        let literal_rhs: bool = match ast.nodes[rhs.raw as usize] {
            Node::Literal(..) | Node::Var(..) | Node::EnvVar { .. } => {
                !matches!(op, AssignOp::Update)
            }
            _ => false,
        };
        if !matches!(op, AssignOp::Update) && !literal_rhs {
            let mut held = eval_held(ast, rhs, &input, &mut rv);
            let end_14__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_14: {
                rt::Flow::Value({
                    if rv.is_empty() {
                        drop_value_iter(std::mem::replace(&mut input, Value::Null));
                        match raise_held(ast, &mut held) {
                            Ok(v) => v,
                            Err(e) => break 'defer_14 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_14 rt::Flow::Return(Ok(()));
                    }
                    if rv.len() > 1 || matches!(held, Some(_)) {
                        for i in 0..rv.len() as u64 {
                            let built = match assign_value(ast, path, op, &input, &rv[i as usize]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_14 rt::Flow::Return(Err(e)),
                            };
                            observe_value_depth(ast, &built);
                            out.push_grown(built);
                        }
                        drop_value_iter(std::mem::replace(&mut input, Value::Null));
                        match raise_held(ast, &mut held) {
                            Ok(v) => v,
                            Err(e) => break 'defer_14 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_14 rt::Flow::Return(Ok(()));
                    }
                })
            };
            drop_held_fault(&mut held);
            match end_14__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => break 'defer_13 v,
            }
        }
        if let Some(owned) = owned_plan_of(ast, path) {
            let steps = &owned.steps[..];
            let rhs_v = if matches!(op, AssignOp::Update) {
                Value::Null
            } else {
                match take_direct_or_rv(ast, rhs, &mut rv) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(input);
                        break 'defer_13 Err(err);
                    }
                }
            };
            match write_owned_slot(ast, steps, owned.iterate, op, rhs, rhs_v, input, out) {
                Ok(v) => v,
                Err(e) => break 'defer_13 Err(e),
            };
            break 'defer_13 Ok(());
        }
        if let Node::DynIndex {
            target,
            key,
            optional: false,
        } = ast.nodes[path.raw as usize]
            && !multiple(&ast.flow, key)
        {
            if matches!(ast.nodes[target.raw as usize], Node::Identity) {
                if matches!(input, Value::Object(_)) {
                    if let Some(key_str) = try_eval_key_str(ast, key) {
                        let rhs_v = if matches!(op, AssignOp::Update) {
                            Value::Null
                        } else {
                            match take_direct_or_rv(ast, rhs, &mut rv) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_value_iter(input);
                                    break 'defer_13 Err(err);
                                }
                            }
                        };
                        match write_owned_root_key_owned(ast, key_str, op, rhs, rhs_v, input, out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        };
                        break 'defer_13 Ok(());
                    }
                }
                let mut keys = Vec::new();
                if let Err(err) = 'try_16: {
                    if matches!(input, Value::Number(_) | Value::Bool(_)) {
                        match eval_limited_buf(ast, key, &input, Some(1), &mut keys) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    } else {
                        match eval_into(ast, key, &input, &mut keys) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                    }
                    Ok(())
                } {
                    drop_value_iter(input);
                    break 'defer_13 Err(err.clone());
                }
                if keys.is_empty() {
                    out.push_grown(input);
                    break 'defer_13 Ok(());
                }
                if keys.len() == 1 {
                    let mut k0 = keys.pop().expect("pop of an empty buffer");
                    if matches!(input, Value::Object(_)) && matches!(k0, Value::Str(..)) {
                        let key_str = match &mut k0 {
                            Value::Str(value) => {
                                let value = rt::deep::take(value);
                                value
                            }
                            _ => Str::new(),
                        };
                        let rhs_v = if matches!(op, AssignOp::Update) {
                            Value::Null
                        } else {
                            match take_direct_or_rv(ast, rhs, &mut rv) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_value_iter(input);
                                    break 'defer_13 Err(err);
                                }
                            }
                        };
                        match write_owned_root_key_owned(ast, key_str, op, rhs, rhs_v, input, out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        };
                        break 'defer_13 Ok(());
                    }
                    let one_step: [PathStep; 1] = [dynamic_step(&k0)];
                    let rhs_v = if matches!(op, AssignOp::Update) {
                        Value::Null
                    } else {
                        match take_direct_or_rv(ast, rhs, &mut rv) {
                            Ok(v) => v,
                            Err(err) => {
                                drop_value_iter(input);
                                break 'defer_13 Err(err);
                            }
                        }
                    };
                    match write_owned_slot(ast, &one_step[..1], false, op, rhs, rhs_v, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                    break 'defer_13 Ok(());
                }
                let mut paths: Vec<Path> = Vec::new();
                let mut p: Vec<PathStep> = Vec::new();
                for ki in 0..keys.len() as u64 {
                    let step = dynamic_step(&keys[ki as usize]);
                    if let Err(err) = project_rev_borrowed(&input, &mut p, &step, &mut paths) {
                        drop_value_iter(input);
                        break 'defer_13 Err(err);
                    }
                }
                if matches!(op, AssignOp::Update) {
                    match apply_multi_paths_owned(ast, paths, op, rhs, &Value::Null, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                } else {
                    let rhs_v = match take_direct_or_rv(ast, rhs, &mut rv) {
                        Ok(v) => v,
                        Err(err) => {
                            drop_value_iter(input);
                            break 'defer_13 Err(err);
                        }
                    };
                    let mut rhs_v_scope = Scoped::new(rhs_v, drop_value_iter);
                    let rhs_v = &mut *rhs_v_scope;
                    match apply_multi_paths_owned(ast, paths, op, rhs, rhs_v, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                }
                break 'defer_13 Ok(());
            }
            // SAFETY: nothing here changes `nodes`.
            let node = unsafe { rt::held(&ast.nodes[target.raw as usize]) };
            if let Node::Field {
                name: outer_name,
                optional: false,
            } = node
            {
                let can_fast_2: bool = match &input {
                    Value::Object(obj) => match json_obj_find_idx(obj, outer_name) {
                        Some(p) => matches!(obj.values[p as usize], Value::Object(_) | Value::Null),
                        None => true,
                    },
                    _ => false,
                };
                if can_fast_2 {
                    if let Some(key_str) = try_eval_key_str(ast, key) {
                        let rhs_v = if matches!(op, AssignOp::Update) {
                            Value::Null
                        } else {
                            match take_direct_or_rv(ast, rhs, &mut rv) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_value_iter(input);
                                    break 'defer_13 Err(err);
                                }
                            }
                        };
                        match write_owned_nested_key_owned(
                            ast, outer_name, key_str, op, rhs, rhs_v, input, out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        };
                        break 'defer_13 Ok(());
                    }
                    let mut keys = Vec::new();
                    if let Err(err) = eval_into(ast, key, &input, &mut keys) {
                        drop_value_iter(input);
                        break 'defer_13 Err(err.clone());
                    }
                    if keys.is_empty() {
                        out.push_grown(input);
                        break 'defer_13 Ok(());
                    }
                    if keys.len() == 1 && matches!(keys[0], Value::Str(..)) {
                        let mut k0 = keys.pop().expect("pop of an empty buffer");
                        let key_str = match &mut k0 {
                            Value::Str(value) => {
                                let value = rt::deep::take(value);
                                value
                            }
                            _ => Str::new(),
                        };
                        let rhs_v = if matches!(op, AssignOp::Update) {
                            Value::Null
                        } else {
                            match take_direct_or_rv(ast, rhs, &mut rv) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_value_iter(input);
                                    break 'defer_13 Err(err);
                                }
                            }
                        };
                        match write_owned_nested_key_owned(
                            ast, outer_name, key_str, op, rhs, rhs_v, input, out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        };
                        break 'defer_13 Ok(());
                    }
                    // Fall back for multi-key or non-string dynamic key on `.outer[key]`:
                    if keys.len() == 1 {
                        let steps_arr: [PathStep; 2] = [
                            PathStep::Key(rt::owned(&outer_name)),
                            dynamic_step(&keys.pop().expect("pop of an empty buffer")),
                        ];
                        let rhs_v = if matches!(op, AssignOp::Update) {
                            Value::Null
                        } else {
                            match take_direct_or_rv(ast, rhs, &mut rv) {
                                Ok(v) => v,
                                Err(err) => {
                                    drop_value_iter(input);
                                    break 'defer_13 Err(err);
                                }
                            }
                        };
                        match write_owned_slot(
                            ast,
                            &steps_arr[..2],
                            false,
                            op,
                            rhs,
                            rhs_v,
                            input,
                            out,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e),
                        };
                        break 'defer_13 Ok(());
                    }
                    drain_buf_iter(&mut keys);
                }
            }
            if let Some(prefix_plan) = owned_plan_of(ast, target)
                && !prefix_plan.iterate
            {
                let mut keys = Vec::new();
                if let Err(err) = eval_into(ast, key, &input, &mut keys) {
                    drop_value_iter(input);
                    break 'defer_13 Err(err.clone());
                }
                if keys.is_empty() {
                    out.push_grown(input);
                    break 'defer_13 Ok(());
                }
                if keys.len() == 1 {
                    let mut full_steps = prefix_plan.steps;
                    full_steps
                        .push_grown(dynamic_step(&keys.pop().expect("pop of an empty buffer")));
                    let steps_view = &full_steps[..];
                    let rhs_v = if matches!(op, AssignOp::Update) {
                        Value::Null
                    } else {
                        match take_direct_or_rv(ast, rhs, &mut rv) {
                            Ok(v) => v,
                            Err(err) => {
                                drop_value_iter(input);
                                break 'defer_13 Err(err);
                            }
                        }
                    };
                    match write_owned_slot(ast, steps_view, false, op, rhs, rhs_v, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                    break 'defer_13 Ok(());
                }
                let base_steps = &prefix_plan.steps[..];
                let mut paths: Vec<Path> = Vec::new();
                let mut p = rt::clone_vec(&prefix_plan.steps);
                for ki in 0..keys.len() as u64 {
                    let step = dynamic_step(&keys[ki as usize]);
                    if let Err(err) = walk_base_and_project_borrowed(
                        &input, base_steps, 0, &mut p, &step, &mut paths,
                    ) {
                        drop_value_iter(input);
                        break 'defer_13 Err(err);
                    }
                }
                if matches!(op, AssignOp::Update) {
                    match apply_multi_paths_owned(ast, paths, op, rhs, &Value::Null, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                } else {
                    let rhs_v = match take_direct_or_rv(ast, rhs, &mut rv) {
                        Ok(v) => v,
                        Err(err) => {
                            drop_value_iter(input);
                            break 'defer_13 Err(err);
                        }
                    };
                    let mut rhs_v_scope = Scoped::new(rhs_v, drop_value_iter);
                    let rhs_v = &mut *rhs_v_scope;
                    match apply_multi_paths_owned(ast, paths, op, rhs, rhs_v, input, out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_13 Err(e),
                    };
                }
                break 'defer_13 Ok(());
            }
        }
        let mut prefix: Vec<PathStep> = Vec::new();
        let mut paths: Vec<Path> = Vec::new();
        if let Err(err) = paths_into(ast, path, &input, &mut prefix, &mut paths) {
            drop_value_iter(input);
            break 'defer_13 Err(err.clone());
        }
        if paths.is_empty() {
            out.push_grown(input);
            break 'defer_13 Ok(());
        }
        if paths.len() == 1 {
            let steps = &paths[0].steps;
            let rhs_v = if matches!(op, AssignOp::Update) {
                Value::Null
            } else {
                match take_direct_or_rv(ast, rhs, &mut rv) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(input);
                        break 'defer_13 Err(err);
                    }
                }
            };
            match write_owned_slot(ast, steps, false, op, rhs, rhs_v, input, out) {
                Ok(v) => v,
                Err(e) => break 'defer_13 Err(e),
            };
            break 'defer_13 Ok(());
        }
        if matches!(op, AssignOp::Update) {
            apply_multi_paths_owned(ast, paths, op, rhs, &Value::Null, input, out)
        } else {
            let rhs_v = match take_direct_or_rv(ast, rhs, &mut rv) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(input);
                    break 'defer_13 Err(err);
                }
            };
            let mut rhs_v_scope = Scoped::new(rhs_v, drop_value_iter);
            let rhs_v = &mut *rhs_v_scope;
            apply_multi_paths_owned(ast, paths, op, rhs, rhs_v, input, out)
        }
    };
    drain_buf_iter(&mut rv);
    end_13__
}

/// `del(PATH)`: `delpaths([path(PATH)])`, with [[delete_paths]] applying jq's order.
pub(crate) fn eval_del_into(
    ast: &mut Ast,
    path: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut paths: Vec<Path> = Vec::new();
    let mut prefix: Vec<PathStep> = Vec::new();
    paths_into(ast, path, input, &mut prefix, &mut paths)?;
    out.push_grown(delete_paths(clone_value(input), paths)?);
    Ok(())
}

pub(crate) fn eval_del_owned_into(
    ast: &mut Ast,
    path: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut paths: Vec<Path> = Vec::new();
    let mut prefix: Vec<PathStep> = Vec::new();
    if let Err(err) = paths_into(ast, path, &input, &mut prefix, &mut paths) {
        drop_value_iter(input);
        return Err(err);
    }
    out.push_grown(delete_paths(input, paths)?);
    Ok(())
}
