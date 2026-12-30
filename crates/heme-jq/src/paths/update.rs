//! `apps/bjq/paths/update.blood`.
use crate::*;

/// A path this evaluator can rewrite where it sits: `.[]` (also `.a[]`) or a chain of existing
/// member and index steps. Anything else — `(.a,.b)`, `select(f)`, slices, `..`, dynamic keys —
/// asks `paths_into` for its paths and keeps the general writer below.
#[derive(Debug)]
pub(crate) struct OwnedPlan {
    pub(crate) steps: Vec<PathStep>,
    pub(crate) iterate: bool,
}

/// The owned plan `path` names, segments left to right, or `None` when only the general writer
/// understands it. A `.[]` may only be its last segment (`.a[]`, never `.a[].b`), an optional
/// step (`?`) and a second `.[]` (`.[][]`) stay general, and a bare
/// `.` is the whole document, which is never worth a copy.
pub(crate) fn owned_plan_of(ast: &Ast, path: NodeId) -> Option<OwnedPlan> {
    let mut rev: Vec<PathStep> = Vec::new();
    let mut iterate: bool = false;
    let mut cur: NodeId = path;
    loop {
        match &ast.nodes[cur.raw as usize] {
            Node::Pipe { left, right } => {
                match &ast.nodes[right.raw as usize] {
                    Node::Field { name, optional } => {
                        if *optional {
                            return None;
                        }
                        rev.push_grown(PathStep::Key(rt::owned(&name)));
                    }
                    Node::Index { index, optional } => {
                        if *optional {
                            return None;
                        }
                        rev.push_grown(array_step(*index));
                    }
                    Node::Iterate(optional) => {
                        if *optional || iterate || !rev.is_empty() {
                            return None;
                        }
                        iterate = true;
                    }
                    _ => return None,
                }
                cur = *left;
            }
            Node::Field { name, optional } => {
                if *optional {
                    return None;
                }
                rev.push_grown(PathStep::Key(rt::owned(&name)));
                return finish_owned_plan(rev, iterate);
            }
            Node::Index { index, optional } => {
                if *optional {
                    return None;
                }
                rev.push_grown(array_step(*index));
                return finish_owned_plan(rev, iterate);
            }
            Node::Iterate(optional) => {
                if *optional || iterate || !rev.is_empty() {
                    return None;
                }
                iterate = true;
                return finish_owned_plan(rev, iterate);
            }
            Node::Identity => return finish_owned_plan(rev, iterate),
            _ => return None,
        }
    }
}

/// `rev` (segments right to left) as the plan's left-to-right steps: one buffer, reversed in
/// place and handed over, so building a plan is one allocation whatever the path's length.
pub(crate) fn finish_owned_plan(rev: Vec<PathStep>, iterate: bool) -> Option<OwnedPlan> {
    let mut steps: Vec<PathStep> = rev;
    let n: u64 = steps.len() as u64;
    if n == 0 && !iterate {
        return None;
    }
    for i in 0..n / 2 {
        steps.swap(i as usize, (n - 1 - i) as usize);
    }
    Some(OwnedPlan { steps, iterate })
}

/// The binary operator an assignment form applies: `+=` is `+`, and `=`, `|=` and `//=` have no
/// operator of their own.
pub(crate) fn assign_binop(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
        AssignOp::Mod => BinOp::Mod,
        _ => BinOp::Add,
    }
}

/// One value updated by `op` and guarded at `eff_steps` enclosing containers (with `v` already
/// sitting at `eff_steps`): `|=` replaces it with the first value its filter makes (and drops it
/// when the filter is `empty`), `=` replaces it with `rv`, `//=` keeps a truthy one, and the rest
/// combine it with `rv`.
pub(crate) fn updated_one_owned_rv(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: Value,
    v: Value,
    eff_steps: u64,
) -> Result<Option<Value>, Fault> {
    if eff_steps > MAX_TREE_DEPTH {
        drop_value_iter(v);
        drop_value_iter(rv);
        return Err(runtime("Path too deep"));
    }
    if matches!(op, AssignOp::Update) {
        drop_value_iter(rv);
        let mut made: Vec<Value> = Vec::new();
        let end_3__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_3: {
            if multiple(&ast.flow, rhs) {
                let mut holder = vec![v];
                let end_4__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_4: {
                    rt::Flow::Value({
                        match eval_limited_buf(ast, rhs, &holder[0], Some(1), &mut made) {
                            Ok(v) => v,
                            Err(e) => break 'defer_4 rt::Flow::Return(Err(e)),
                        };
                    })
                };
                drain_buf_iter(&mut holder);
                match end_4__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_3 rt::Flow::Return(v),
                }
            } else {
                match eval_owned_into(ast, rhs, v, &mut made) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e)),
                };
            }
            if made.is_empty() {
                break 'defer_3 rt::Flow::Return(Ok(None));
            }
            reverse_buf(&mut made);
            break 'defer_3 rt::Flow::Return(Ok(Some(
                match graft_depth_guard(ast, made.pop().expect("pop of an empty buffer"), eff_steps)
                {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e)),
                },
            )));
        };
        drain_buf_iter(&mut made);
        match end_3__ {
            rt::Flow::Return(v) => return v,
        }
    }
    if matches!(op, AssignOp::Set) {
        drop_value_iter(v);
        return Ok(Some(graft_depth_guard(ast, rv, eff_steps)?));
    }
    if matches!(op, AssignOp::Alt) {
        if truthy(&v) {
            drop_value_iter(rv);
            return Ok(Some(v));
        }
        drop_value_iter(v);
        return Ok(Some(graft_depth_guard(ast, rv, eff_steps)?));
    }
    if matches!(op, AssignOp::Add) && matches!(rv, Value::Null) {
        if eff_steps > ast.max_depth_ub {
            ast.max_depth_ub = eff_steps;
        }
        return Ok(Some(v));
    }
    if matches!(op, AssignOp::Add)
        && ((matches!(v, Value::List(_)) && matches!(rv, Value::List(_)))
            || (matches!(v, Value::Object(_)) && matches!(rv, Value::Object(_))))
    {
        let checked_rv = match graft_depth_guard(ast, rv, eff_steps) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(v);
                return Err(err);
            }
        };
        return Ok(Some(value_add_owned(v, checked_rv)?));
    }
    if matches!(op, AssignOp::Add) && matches!(v, Value::Str(_)) && matches!(rv, Value::Str(_)) {
        let merged = value_add_owned(v, rv)?;
        return Ok(Some(graft_depth_guard(ast, merged, eff_steps)?));
    }
    if matches!(op, AssignOp::Mul)
        && matches!(v, Value::Object(_))
        && matches!(rv, Value::Object(_))
    {
        let checked_rv = match graft_depth_guard(ast, rv, eff_steps) {
            Ok(v) => v,
            Err(err) => {
                drop_value_iter(v);
                return Err(err);
            }
        };
        return Ok(Some(value_mul_owned(v, checked_rv)?));
    }
    let res = match binary(assign_binop(op), &v, &rv) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(v);
            drop_value_iter(rv);
            return Err(err);
        }
    };
    drop_value_iter(v);
    drop_value_iter(rv);
    Ok(Some(graft_depth_guard(ast, res, eff_steps)?))
}

pub(crate) fn updated_one(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    v: Value,
) -> Result<Option<Value>, Fault> {
    if matches!(op, AssignOp::Update) {
        let mut made: Vec<Value> = Vec::new();
        if !multiple(&ast.flow, rhs) {
            eval_owned_into(ast, rhs, v, &mut made)?;
        } else {
            if let Err(err) = eval_limited_buf(ast, rhs, &v, Some(1), &mut made) {
                drop_value_iter(v);
                return Err(err);
            }
            drop_value_iter(v);
        }
        if made.is_empty() {
            return Ok(None);
        }
        if made.len() == 1 {
            return Ok(Some(made.pop().expect("pop of an empty buffer")));
        }
        let res = clone_value(&made[0]);
        drain_buf_iter(&mut made);
        return Ok(Some(res));
    }
    if matches!(op, AssignOp::Set) {
        return Ok(Some(clone_value(rv)));
    }
    if matches!(op, AssignOp::Alt) {
        if truthy(&v) {
            return Ok(Some(v));
        }
        return Ok(Some(clone_value(rv)));
    }
    Ok(Some(binary(assign_binop(op), &v, rv)?))
}

/// Moves slot `at` out of `b` and leaves the last element in its place; `put_slot` afterwards
/// hands the updated value back and restores the order, so one member is rewritten with two
/// swaps and no clone.
pub(crate) fn take_slot(b: &mut Vec<Value>, at: u64) -> Value {
    let last: u64 = b.len() as u64 - 1;
    b.swap(at as usize, last as usize);
    b.pop().expect("pop of an empty buffer")
}

pub(crate) fn put_slot(b: &mut Vec<Value>, at: u64, x: Value) {
    b.push_grown(x);
    let last: u64 = b.len() as u64 - 1;
    b.swap(at as usize, last as usize);
}

/// Closes the gap a `take_slot` left: the last element it parked at `at` rotates back to the
/// end, so every other element keeps its order with swaps only.
pub(crate) fn close_gap(b: &mut Vec<Value>, at: u64) {
    let mut i: u64 = at;
    while i + 1 < b.len() as u64 {
        b.swap(i as usize, (i + 1) as usize);
        i = i + 1;
    }
}

/// `keys` without the name at `pos`, the rest moved across in order (never cloned).
pub(crate) fn without_name(mut keys: Vec<Str>, pos: u64) -> Vec<Str> {
    let mut kept: Vec<Str> = Vec::new();
    buf_reserve(&mut kept, keys.len() as u64);
    reverse_names(&mut keys);
    let mut at: u64 = 0;
    while !keys.is_empty() {
        let name: Str = keys.pop().expect("pop of an empty buffer");
        if at != pos {
            kept.push_grown(name);
        }
        at = at + 1;
    }
    kept
}

/// `.[] op` — and `.[] |= f` — over every element in order: an element whose update is `empty`
/// goes away, exactly as jq drops it, and the elements that stay keep jq's order.
pub(crate) fn update_all_owned(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(v, Value::List(_)) {
        update_array_owned(ast, op, rhs, rv, v, out)?;
        return Ok(());
    }
    if !matches!(v, Value::Object(_)) {
        // `owned_path_ready` sends `.[]` over anything else to the general writer, so a clone
        // here costs nothing on a road nothing takes.
        out.push_grown(clone_value(&v));
        return Ok(());
    }
    update_object_owned(ast, op, rhs, rv, v, out)
}

/// `.[] op` over an owned array: every element is read from the buffer this evaluator owns.
pub(crate) fn update_array_owned(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    mut v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut v {
        Value::List(items) => {
            let items = rt::deep::take(items);
            let src: Vec<Value> = items;
            drain_list_owned(ast, op, rhs, rv, src, out)
        }
        _ => Ok(()),
    }
}

/// `.[] op` over an owned object: names and values walk together, in member order.
pub(crate) fn update_object_owned(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    mut v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut v {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            drain_object_owned(ast, op, rhs, rv, ObjAccum::from_json_obj(obj), out)
        }
        _ => Ok(()),
    }
}

/// `.[] op` over an owned array, element by element in order. `items` arrives through a `move`
/// parameter on purpose: a match payload is a view, and popping a viewed buffer copies the
/// prefix instead of handing the element over.
pub(crate) fn drain_list_owned(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    items: Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut src: Vec<Value> = items;
    let mut kept: Vec<Value> = Vec::new();
    buf_reserve(&mut kept, src.len() as u64);
    reverse_buf(&mut src);
    while !src.is_empty() {
        let cur: Value = src.pop().expect("pop of an empty buffer");
        if let Some(next) = updated_one(ast, op, rhs, rv, cur)? {
            kept.push_grown(next);
        }
    }
    out.push_grown(guard_container_depth(ast, Value::List(kept), 1)?);
    Ok(())
}

/// The object arm of `drain_list_owned`: names and values walk together, and a member whose
/// update is `empty` goes away with its name.
pub(crate) fn drain_object_owned(
    ast: &mut Ast,
    op: AssignOp,
    rhs: NodeId,
    rv: &Value,
    acc: ObjAccum,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut src: ObjAccum = acc;
    let mut kept: ObjAccum = ObjAccum::new();
    buf_reserve(&mut kept.keys, src.keys.len() as u64);
    buf_reserve(&mut kept.values, src.values.len() as u64);
    reverse_names(&mut src.keys);
    reverse_buf(&mut src.values);
    while !src.values.is_empty() {
        let name: Str = src.keys.pop().expect("pop of an empty buffer");
        let cur: Value = src.values.pop().expect("pop of an empty buffer");
        if let Some(next) = updated_one(ast, op, rhs, rv, cur)? {
            kept.keys.push_grown(name);
            kept.values.push_grown(next);
        }
    }
    out.push_grown(guard_container_depth(ast, kept.into_value(), 1)?);
    Ok(())
}
