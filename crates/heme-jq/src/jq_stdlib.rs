//! `apps/bjq/jq_stdlib.blood`.
use crate::*;

// ---------------------------------------------------------------- paths as JSON arrays
/// One `PathStep` as the JSON value jq's `paths` prints: a member name or an array index.
pub(crate) fn path_step_value(s: &PathStep) -> Value {
    match s {
        PathStep::Key(name) => Value::Str(rt::owned(&name)),
        PathStep::Idx { at, spelling } => {
            let text = match spelling {
                Some(n) => rt::owned(&n),
                None => i64_text(*at),
            };
            Value::Number(Number { text })
        }
        PathStep::Range { start, end, raw } => match raw {
            Some(obj) => clone_value(obj),
            None => slice_step_object(*start, *end),
        },
        PathStep::NaN => number_of(f64::NAN),
        PathStep::Raw(key) => clone_value(key),
    }
}

pub(crate) fn path_bound(bound: Option<SliceBound>) -> Value {
    match bound {
        None => Value::Null,
        Some(SliceBound::Int(v)) => num_value(v),
        Some(SliceBound::Float(f)) => number_of(f),
    }
}

/// The JSON array a path built from `steps` spells, e.g. `["a",0,"b"]`.
pub(crate) fn path_value_of(steps: &[PathStep]) -> Value {
    let mut items: Vec<Value> = Vec::new();
    buf_reserve(&mut items, steps.len() as u64);
    for i in 0..steps.len() as u64 {
        items.push_grown(path_step_value(&steps[i as usize]));
    }
    list_of(items)
}

/// The steps a `getpath`/`setpath`/`delpaths` path array names. A member is a string, an index
/// a number (truncated toward zero as jq's `(int)` cast is), and `{"start": s, "end": e}` a
/// slice whose bounds must both be present and be null or a number — jq's own `parse_slice`
/// refuses anything else with "Array/string slice indices must be integers".
pub(crate) fn path_steps_of_value(v: &Value) -> Result<Vec<PathStep>, Fault> {
    match v {
        Value::List(items) => {
            let mut steps: Vec<PathStep> = Vec::with_capacity(items.len());
            for i in 0..items.len() as u64 {
                steps.push_grown(dynamic_step(&items[i as usize]));
            }
            Ok(steps)
        }
        _ => Err(runtime("Path must be specified as an array")),
    }
}

/// The `Range` step a `{"start":..,"end":..}` path element names. Both members must be there
/// (missing is jq's error, not an open end) and each must be null or a number; a NaN bound is
/// the open end jq's `parse_slice` makes of it.
pub(crate) fn slice_step_of(
    obj: &Value,
    keys: &Vec<Str>,
    values: &Vec<Value>,
) -> Result<PathStep, Fault> {
    let mut start: Option<SliceBound> = None;
    let mut end: Option<SliceBound> = None;
    let mut seen_start: bool = false;
    let mut seen_end: bool = false;
    for i in 0..keys.len() as u64 {
        let name = &keys[i as usize];
        if name == "start" {
            seen_start = true;
            start = slice_bound_step(&values[i as usize])?;
        } else if name == "end" {
            seen_end = true;
            end = slice_bound_step(&values[i as usize])?;
        }
    }
    if !seen_start || !seen_end {
        return Err(runtime("Array/string slice indices must be integers"));
    }
    Ok(PathStep::Range {
        start,
        end,
        raw: Some(clone_value(obj)),
    })
}

/// One slice bound from a path element: null is the open end and a number keeps its exact value
/// (jq rounds the start down and the end up when it resolves the slice), so a `nan` bound stays
/// a NaN float and resolves to the open end.
pub(crate) fn slice_bound_step(v: &Value) -> Result<Option<SliceBound>, Fault> {
    match v {
        Value::Null => Ok(None),
        Value::Number(value) => Ok(Some(slice_bound_of_text(&value.text))),
        _ => Err(runtime("Array/string slice indices must be integers")),
    }
}

// ---------------------------------------------------------------- number guards
/// jq's own ordering of a number against zero: NaN sorts below every number, so `nan < 0` is
/// true (jq's `flatten` leans on this to refuse a NaN depth).
pub(crate) fn jq_number_lt0(x: f64) -> bool {
    x.is_nan() || x < 0.0
}

/// The integer `x` truncates toward, or `None` when the cast would be out of range. Blood's
/// `f64.to_i64` is `fptosi`, which is undefined for NaN, the infinities and anything past
/// `i64`; every conversion in this file goes through here.
pub(crate) fn f64_to_i64_checked(x: f64) -> Option<i64> {
    if x.is_nan() {
        return None;
    }
    if x >= 9223372036854775808.0 {
        return None;
    }
    if x < -9223372036854775808.0 {
        return None;
    }
    Some(x as i64)
}

// ---------------------------------------------------------------- any / all
/// Whether `input`'s elements or the values `gen` makes reach the conclusion first, for `any`
/// (one truthy condition decides) and `all` (one falsey condition decides). With no condition
/// the value itself is the predicate. Both stop the generator the moment the answer is known, so
/// `any(repeat(true); .)` and `any(recurse(.+1); . > 3)` answer instead of running forever:
/// jq's own definitions are `isempty(gen|cond or empty)|not` and `isempty(gen|cond and empty)`,
/// and a condition that makes no value is neutral for both.
pub(crate) fn any_all_into(
    ast: &mut Ast,
    gen_: Option<NodeId>,
    cond: Option<NodeId>,
    input: &Value,
    want_all: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mode: ProbeMode = if want_all {
        ProbeMode::Falsey
    } else {
        ProbeMode::Truthy
    };
    let found: bool = quantifier_answer(ast, gen_, cond, mode, 0, input)?;
    out.push_grown(Value::Bool(if want_all { !found } else { found }));
    Ok(())
}

// ---------------------------------------------------------------- flatten
/// jq's `_flatten($x)` on an array's items: only an array child seen while `depth` is not zero
/// is flattened again with one less; every other value — an object at any depth included — is
/// appended as it stands. The depth is a double, so a fractional depth never reaches zero and
/// flattens completely, exactly jq's `$x - 1` on its number values.
#[derive(Debug)]
pub(crate) struct FlattenFrame {
    pub(crate) items: Vec<Value>,
    pub(crate) at: u64,
    pub(crate) depth: f64,
}

pub(crate) fn flatten_frame_of(items: Vec<Value>, at: u64, depth: f64) -> FlattenFrame {
    FlattenFrame { items, at, depth }
}

pub(crate) fn flatten_deep(items: &Vec<Value>, depth: f64, out: &mut Vec<Value>) {
    let mut start = Vec::new();
    buf_reserve(&mut start, items.len() as u64);
    for i in 0..items.len() as u64 {
        start.push_grown(clone_value(&items[i as usize]));
    }
    let mut stack: Vec<FlattenFrame> = Vec::new();
    stack.push_grown(flatten_frame_of(start, 0, depth));
    while !stack.is_empty() {
        let top = stack.pop().expect("pop of an empty buffer");
        let mut b = top.items;
        let d = top.depth;
        let mut idx = top.at;
        while idx < b.len() as u64 {
            let mut elem = take_slot_null(&mut b, idx);
            idx += 1;
            match &mut elem {
                Value::List(inner) => {
                    let inner = rt::deep::take(inner);
                    if d != 0.0 {
                        if idx < b.len() as u64 {
                            stack.push_grown(flatten_frame_of(b, idx, d));
                            stack.push_grown(flatten_frame_of(inner, 0, d - 1.0));
                            break;
                        }
                        stack.push_grown(flatten_frame_of(inner, 0, d - 1.0));
                        break;
                    } else {
                        out.push_grown(list_of(inner));
                    }
                }
                Value::Object(obj) => {
                    let obj = rt::deep::take(obj);
                    out.push_grown(Value::Object(obj))
                }
                Value::Null => out.push_grown(Value::Null),
                Value::Bool(value) => {
                    let value = *value;
                    out.push_grown(Value::Bool(value))
                }
                Value::Number(value) => {
                    let value = rt::deep::take(value);
                    out.push_grown(Value::Number(value))
                }
                Value::Str(value) => {
                    let value = rt::deep::take(value);
                    out.push_grown(Value::Str(value))
                }
            }
        }
    }
}

pub(crate) fn flatten_items_at(
    items: &Vec<Value>,
    depth: f64,
    level: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if level >= FAST_WALK_DEPTH {
        flatten_deep(items, depth, out);
        return Ok(());
    }
    for i in 0..items.len() as u64 {
        match &items[i as usize] {
            Value::List(inner) => {
                if depth != 0.0 {
                    flatten_items_at(inner, depth - 1.0, level + 1, out)?;
                } else {
                    {
                        let mut cp = Vec::new();
                        buf_reserve(&mut cp, inner.len() as u64);
                        for i in 0..inner.len() as u64 {
                            cp.push_grown(clone_value(&inner[i as usize]));
                        }
                        out.push_grown(Value::List(cp));
                    }
                }
            }
            other => out.push_grown(clone_value(other)),
        }
    }
    Ok(())
}

pub(crate) fn flatten_items(
    items: &Vec<Value>,
    depth: f64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    flatten_items_at(items, depth, 0, out)
}

/// One input flattened at `depth`: `.[]` of an array or object, the answer always an array.
pub(crate) fn flattened(input: &Value, depth: f64) -> Result<Value, Fault> {
    let mut flat = Vec::new();
    match input {
        Value::List(items) | Value::Object(JsonObj { values: items, .. }) => {
            flatten_items(items, depth, &mut flat)?
        }
        other => fail_iterate(other)?,
    }
    Ok(list_of(flat))
}

pub(crate) fn flatten_depth(input: &Value, arg: &Value) -> Result<f64, Fault> {
    let depth = match arg {
        Value::Number(value) => text_f64(&value.text),
        Value::Null | Value::Bool(_) => -1.0,
        other => {
            // Subtraction is only evaluated on descending into a list.
            match input {
                Value::List(items) | Value::Object(JsonObj { values: items, .. }) => {
                    for i in 0..items.len() as u64 {
                        if matches!(items[i as usize], Value::List(_)) {
                            return Err(arithmetic_fault(other, &num_value(1), "subtracted"));
                        }
                    }
                }
                _ => {}
            }
            0.0
        }
    };
    if jq_number_lt0(depth) {
        return Err(runtime("flatten depth must not be negative"));
    }
    Ok(depth)
}

// ---------------------------------------------------------------- with_entries
pub(crate) fn with_entries_value_assign(ast: &Ast, arg: NodeId) -> Option<(AssignOp, NodeId)> {
    let Node::Assign { path, op, rhs } = &ast.nodes[arg.raw as usize] else {
        return None;
    };
    let Node::Field {
        name,
        optional: false,
    } = &ast.nodes[path.raw as usize]
    else {
        return None;
    };
    if name != "value" || multiple(&ast.flow, *rhs) {
        return None;
    }
    // Match eval_assign_owned_into: only hoist pure atom RHS nodes (has_effects omits FreshLabel).
    if !matches!(*op, AssignOp::Update)
        && !matches!(
            ast.nodes[rhs.raw as usize],
            Node::Literal(_) | Node::Var(_) | Node::EnvVar { .. }
        )
    {
        return None;
    }
    Some((*op, *rhs))
}

pub(crate) fn with_entries_push_mapped(
    ast: &mut Ast,
    acc: &mut ObjAccum,
    depth_err: &mut Option<Fault>,
    defer_err: &mut Option<Fault>,
    scratch: &mut Vec<Value>,
) -> Result<(), Fault> {
    let m = scratch.len() as u64;
    if m == 0 {
        return Ok(());
    }
    for j in 0..m {
        let raw = std::mem::replace(&mut scratch[j as usize], Value::Null);
        let entry = check_virtual_elem_depth(raw, 0, &mut ast.max_depth_ub, depth_err)?;
        if matches!(depth_err, Some(_)) || matches!(defer_err, Some(_)) {
            drop_value_iter(entry);
            continue;
        }
        let res: Option<Fault> = match 'try_11: {
            match push_from_entry(acc, &entry) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err.clone()),
        };
        drop_value_iter(entry);
        if let Some(err) = &res {
            *defer_err = Some(err.clone());
        }
    }
    scratch.truncate(0);
    Ok(())
}

/// `with_entries(f)` is `to_entries | map(f) | from_entries`: every entry `f` makes is joined
/// into one object by the same rules `from_entries` follows.
pub(crate) fn with_entries_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !ast.effects
        && ast.max_depth_ub + 2 <= MAX_TREE_DEPTH
        && let Value::Object(obj) = input
    {
        if let Some((op, rhs)) = with_entries_value_assign(ast, arg) {
            let n = obj.keys.len() as u64;
            if n == 0 {
                out.push_grown(object_of(Vec::new(), Vec::new()));
                return Ok(());
            }
            let mut scratch = Vec::new();
            let end_12__: rt::Flow<
                std::convert::Infallible,
                _,
                std::convert::Infallible,
                std::convert::Infallible,
            > = 'defer_12: {
                let rv: Value = if matches!(op, AssignOp::Update) {
                    Value::Null
                } else {
                    match eval_into(ast, rhs, &Value::Null, &mut scratch) {
                        Ok(v) => v,
                        Err(e) => break 'defer_12 rt::Flow::Return(Err(e)),
                    };
                    scratch.pop().expect("pop of an empty buffer")
                };
                let mut rv_scope = Scoped::new(rv, drop_value_iter);
                let rv = &mut *rv_scope;
                let mut ks = Vec::new();
                let mut vs = Vec::new();
                buf_reserve(&mut ks, n);
                buf_reserve(&mut vs, n);
                let end_13__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_13: {
                    let mut depth_err: Option<Fault> = None;
                    for i in 0..n {
                        let nv: Value = if matches!(op, AssignOp::Update) {
                            match eval_into(ast, rhs, &obj.values[i as usize], &mut scratch) {
                                Ok(v) => v,
                                Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                            };
                            if scratch.is_empty() {
                                Value::Null
                            } else {
                                scratch.pop().expect("pop of an empty buffer")
                            }
                        } else if matches!(op, AssignOp::Set) {
                            clone_value(rv)
                        } else if matches!(op, AssignOp::Alt) {
                            let cur = &obj.values[i as usize];
                            if truthy(cur) {
                                clone_value(cur)
                            } else {
                                clone_value(rv)
                            }
                        } else {
                            match binary(assign_binop(op), &obj.values[i as usize], rv) {
                                Ok(v) => v,
                                Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                            }
                        };
                        let checked = match check_virtual_elem_depth(
                            nv,
                            1,
                            &mut ast.max_depth_ub,
                            &mut depth_err,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 rt::Flow::Return(Err(e)),
                        };
                        ks.push_grown(obj.keys[i as usize].clone());
                        vs.push_grown(checked);
                    }
                    if let Some(err) = &depth_err {
                        break 'defer_13 rt::Flow::Return(Err(err.clone()));
                    }
                    let done_vs = std::mem::replace(&mut vs, Vec::new());
                    out.push_grown(object_of_parts(ks, done_vs, rt::clone_vec(&obj.index)));
                    break 'defer_13 rt::Flow::Return(Ok(()));
                };
                drain_buf_iter(&mut vs);
                match end_13__ {
                    rt::Flow::Return(v) => break 'defer_12 rt::Flow::Return(v),
                }
            };
            drain_buf_iter(&mut scratch);
            match end_12__ {
                rt::Flow::Return(v) => return v,
            }
        }
        let n = obj.keys.len() as u64;
        let mut acc = ObjAccum::new();
        buf_reserve(&mut acc.keys, n);
        buf_reserve(&mut acc.values, n);
        let mut scratch = Vec::new();
        let end_15__: rt::Flow<
            std::convert::Infallible,
            _,
            std::convert::Infallible,
            std::convert::Infallible,
        > = 'defer_15: {
            let mut depth_err: Option<Fault> = None;
            let mut defer_err: Option<Fault> = None;
            for i in 0..n {
                let e = entry_obj(
                    Value::Str(obj.keys[i as usize].clone()),
                    clone_value(&obj.values[i as usize]),
                );
                if let Err(err) = 'try_17: {
                    match eval_owned_into(ast, arg, e, &mut scratch) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    };
                    match with_entries_push_mapped(
                        ast,
                        &mut acc,
                        &mut depth_err,
                        &mut defer_err,
                        &mut scratch,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_17 Err(e),
                    }
                    Ok(())
                } {
                    drop_value_iter(std::mem::replace(&mut acc, ObjAccum::new()).into_value());
                    break 'defer_15 rt::Flow::Return(Err(err));
                }
            }
            if let Some(err) = &depth_err {
                drop_value_iter(acc.into_value());
                break 'defer_15 rt::Flow::Return(Err(err.clone()));
            }
            if let Some(err) = &defer_err {
                drop_value_iter(acc.into_value());
                break 'defer_15 rt::Flow::Return(Err(err.clone()));
            }
            out.push_grown(acc.into_value());
            break 'defer_15 rt::Flow::Return(Ok(()));
        };
        drain_buf_iter(&mut scratch);
        match end_15__ {
            rt::Flow::Return(v) => return v,
        }
    }
    let mut encoded = Vec::new();
    entries_into(ast, input, &mut encoded)?;
    let mut mapped = Vec::new();
    let end_18__ = 'defer_18: {
        match map_by_owned_into(
            ast,
            arg,
            encoded.pop().expect("pop of an empty buffer"),
            &mut mapped,
        ) {
            Ok(v) => v,
            Err(e) => break 'defer_18 Err(e),
        };
        from_entries_into(&mapped[0], out)
    };
    drain_buf_iter(&mut mapped);
    end_18__
}

// ---------------------------------------------------------------- type selectors
#[derive(Clone, Copy, Debug)]
pub(crate) enum TypePick {
    Arrays,
    Objects,
    Iterables,
    Booleans,
    Numbers,
    Normals,
    Finites,
    Strings,
    Nulls,
    Scalars,
}

/// Whether the double `x` is an IEEE-754 normal: exponent neither zero (zero and subnormals) nor
/// all ones (infinity and NaN). C `isnormal`.
pub(crate) fn f64_is_normal(x: f64) -> bool {
    let e: u64 = (x.to_bits() >> 52u64) & 0x7ff;
    e != 0 && e != 0x7ff
}

pub(crate) fn type_pick_holds(which: TypePick, v: &Value) -> bool {
    match which {
        TypePick::Arrays => matches!(v, Value::List(_)),
        TypePick::Objects => matches!(v, Value::Object(_)),
        TypePick::Iterables => matches!(v, Value::List(_)) || matches!(v, Value::Object(_)),
        TypePick::Booleans => matches!(v, Value::Bool(_)),
        TypePick::Numbers => matches!(v, Value::Number(_)),
        TypePick::Normals => match v {
            Value::Number(value) => f64_is_normal(text_f64(&value.text)),
            _ => false,
        },
        // jq's `isfinite` is `type == "number" and (isinfinite | not)`, so NaN counts.
        TypePick::Finites => match v {
            Value::Number(value) => !text_f64(&value.text).is_infinite(),
            _ => false,
        },
        TypePick::Strings => matches!(v, Value::Str(_)),
        TypePick::Nulls => matches!(v, Value::Null),
        TypePick::Scalars => !matches!(v, Value::List(_)) && !matches!(v, Value::Object(_)),
    }
}

/// `arrays`, `objects`, `iterables`, `booleans`, `numbers`, `normals`, `finites`, `strings`,
/// `nulls` and `scalars`: `select(type == ...)` with no value cloning when it does not match.
pub(crate) fn type_pick_of_builtin(op: Builtin) -> Option<TypePick> {
    match op {
        Builtin::Arrays => Some(TypePick::Arrays),
        Builtin::Objects => Some(TypePick::Objects),
        Builtin::Iterables => Some(TypePick::Iterables),
        Builtin::Booleans => Some(TypePick::Booleans),
        Builtin::Numbers => Some(TypePick::Numbers),
        Builtin::Normals => Some(TypePick::Normals),
        Builtin::Finites => Some(TypePick::Finites),
        Builtin::Strings => Some(TypePick::Strings),
        Builtin::Nulls => Some(TypePick::Nulls),
        Builtin::Scalars => Some(TypePick::Scalars),
        _ => None,
    }
}

pub(crate) fn type_select_into(which: TypePick, input: &Value, out: &mut Vec<Value>) {
    if type_pick_holds(which, input) {
        out.push_grown(clone_value(input));
    }
}

// ---------------------------------------------------------------- IN / INDEX / JOIN / pick
/// `IN(s)` and `IN(src; s)`: jq's `any(s == .; .)` and `any(src == s; .)`, one boolean.
/// Both stop at the first equal pair, so `2 | IN(2, 1/0)` answers true without evaluating the
/// divisor. The second filter runs first in the two-argument form, which is what makes
/// `null | IN(1/0; empty)` false instead of an error.
pub(crate) fn in_stream_into(
    ast: &mut Ast,
    a: NodeId,
    b: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let found: bool = match b {
        None => in_one_answer(ast, a, input)?,
        Some(snode) => in_two_answer(ast, a, snode, input)?,
    };
    out.push_grown(Value::Bool(found));
    Ok(())
}

/// `tostring` exactly as `INDEX` uses it for a key: a string is itself, anything else its JSON.
pub(crate) fn key_text(v: &Value) -> Str {
    match v {
        Value::Str(value) => rt::owned(&value),
        other => to_json_text(other),
    }
}

/// `INDEX(stream; idx_expr)` and `INDEX(idx_expr)`: one object keyed by `idx|tostring`, each
/// member holding the row it came from. The stream is `.[]` for the one-argument form.
pub(crate) fn index_stream_into(
    ast: &mut Ast,
    stream: Option<NodeId>,
    idx: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut rows: Vec<Value> = Vec::new();
    match stream {
        Some(s) => eval_into(ast, s, input, &mut rows)?,
        None => iterate_into(input, false, 0, &mut rows)?,
    }
    let mut acc: ObjAccum = ObjAccum::new();
    for i in 0..rows.len() as u64 {
        let row = &rows[i as usize];
        let mut keys: Vec<Value> = Vec::new();
        eval_into(ast, idx, row, &mut keys)?;
        for k in 0..keys.len() as u64 {
            let name: Str = key_text(&keys[k as usize]);
            acc.set(&name, clone_value(row));
        }
    }
    out.push_grown(guard_container_depth(ast, acc.into_value(), 1)?);
    Ok(())
}

/// One joined pair: the row followed by every value the index holds under `idx_expr` (jq's array
/// constructor collects a multi-valued lookup as extra elements).
pub(crate) fn join_pair_into(
    ast: &mut Ast,
    index: &Value,
    idx_expr: NodeId,
    row: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut pair: Vec<Value> = Vec::new();
    pair.push_grown(clone_value(row));
    let mut keys: Vec<Value> = Vec::new();
    eval_into(ast, idx_expr, row, &mut keys)?;
    for k in 0..keys.len() as u64 {
        dyn_index_into(index, &keys[k as usize], false, &mut pair)?;
    }
    out.push_grown(guard_container_depth(ast, list_of(pair), 1)?);
    Ok(())
}

/// `JOIN($idx; idx_expr)`: `[.[] | [., $idx[idx_expr]]]`, one array per index object.
pub(crate) fn join_index_into(
    ast: &mut Ast,
    a: NodeId,
    idx_expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut indexes: Vec<Value> = Vec::new();
    let end_22__ = {
        let mut held = eval_held(ast, a, input, &mut indexes);
        let end_23__ = 'defer_23: {
            // jq evaluates the index filter first: an index stream with no value makes the whole call
            // empty, so `5 | JOIN(empty; .id)` never iterates `5`.
            if !indexes.is_empty() {
                let mut rows = Vec::new();
                let end_24__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_24: {
                    rt::Flow::Value({
                        match iterate_into(input, false, 0, &mut rows) {
                            Ok(v) => v,
                            Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                        };
                        for i in 0..indexes.len() as u64 {
                            let mut pairs: Vec<Value> = Vec::new();
                            for r in 0..rows.len() as u64 {
                                match join_pair_into(
                                    ast,
                                    &indexes[i as usize],
                                    idx_expr,
                                    &rows[r as usize],
                                    &mut pairs,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                                };
                            }
                            out.push_grown(match guard_container_depth(ast, list_of(pairs), 1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_24 rt::Flow::Return(Err(e)),
                            });
                        }
                    })
                };
                drain_buf_iter(&mut rows);
                match end_24__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_23 v,
                }
            }
            raise_held(ast, &mut held)
        };
        drop_held_fault(&mut held);
        end_23__
    };
    drain_buf_iter(&mut indexes);
    end_22__
}

/// The three- and four-argument `JOIN` outside a pipe: [[join_stream_limited]] into `out`.
pub(crate) fn join_stream_into(
    ast: &mut Ast,
    a: NodeId,
    b: NodeId,
    c: NodeId,
    d: Option<NodeId>,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut sink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_28 = DiscardStdio::provide();

        match 'try_27: {
            match join_stream_limited(ast, a, b, c, d, input, &no_conts(), 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(err) => Some(err),
        }
    };
    *out = sink.items;
    if let Some(err) = failed {
        return Err(err);
    };
    Ok(())
}

/// `pick(pathexps)`: jq's `reduce path(pathexps) as $a (null; setpath($a; $in|getpath($a)))`.
pub(crate) fn pick_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut paths: Vec<Path> = Vec::new();
    let mut prefix: Vec<PathStep> = Vec::new();
    paths_into(ast, arg, input, &mut prefix, &mut paths)?;
    let mut acc: Value = Value::Null;
    for i in 0..paths.len() as u64 {
        let got: Value = path_value(input, &paths[i as usize].steps, 0)?;
        acc = path_set(acc, &paths[i as usize].steps, 0, got)?;
    }
    observe_value_depth(ast, &acc);
    out.push_grown(acc);
    Ok(())
}

// ---------------------------------------------------------------- builtins
pub(crate) fn builtins_into(out: &mut Vec<Value>) {
    let mut items = Vec::new();
    buf_reserve(&mut items, BUILTINS.len() as u64);
    for &spec in BUILTINS.iter() {
        items.push_grown(Value::Str(rt::text(&[
            &builtin_name(spec.kind),
            &"/",
            &spec.arity,
        ])));
    }
    out.push_grown(list_of(items));
}

// ---------------------------------------------------------------- skip
/// One count of `skip($n; expr)`: matches jq 1.8's `if $n > 0 then foreach ... elif $n == 0 then expr else error(...)`.
pub(crate) fn skip_count(
    ast: &mut Ast,
    count: &Value,
    expr: NodeId,
    v: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let CountDemand::Bound(want) = generator_count(ast, Builtin::Skip, count, expr, v)? else {
        return Ok(());
    };
    if matches!(want, Some(0)) {
        eval_stage_limited(ast, expr, conts, at, v, stop, sink)?;
        return Ok(());
    }
    let slot = ast.counters.len() as u64;
    ast.counters.push_grown(0);
    let end_31__ = {
        let inner = conts_prefix(
            Cont {
                id: expr,
                env: ast.cur,
                kind: ContKind::Skip { slot, want },
            },
            conts,
            at,
        );
        eval_stage_limited(ast, expr, &inner, 0, v, stop, sink)
    };
    ast.counters.truncate(slot as usize);
    end_31__
}

/// `skip(n; f)` streamed: drops the first `n` outputs of `f` without materializing them and forwards
/// every remaining output through `conts`.
pub(crate) fn skip_by_limited(
    ast: &mut Ast,
    count: NodeId,
    expr: NodeId,
    input: &Value,
    conts: &Vec<Cont>,
    at: u64,
    stop: Option<u64>,
    sink: &mut EvalSink,
) -> Result<(), Fault> {
    let mut counts = Vec::new();
    eval_into(ast, count, input, &mut counts)?;
    for i in 0..counts.len() as u64 {
        if sink_reached(sink, stop) {
            return Ok(());
        }
        skip_count(ast, &counts[i as usize], expr, input, conts, at, stop, sink)?;
    }
    Ok(())
}

pub(crate) fn skip_by_into(
    ast: &mut Ast,
    count: NodeId,
    expr: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let empty: Vec<Cont> = Vec::new();
    let taken = std::mem::take(out);
    *out = Vec::new();
    let mut sink = sink_buf(taken);
    let failed: Option<Fault> = {
        let _layer_34 = DiscardStdio::provide();

        match 'try_33: {
            match skip_by_limited(ast, count, expr, input, &empty, 0, None, &mut sink) {
                Ok(v) => v,
                Err(e) => break 'try_33 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Fault { kind, msg, path }) => Some(Fault { kind, msg, path }),
        }
    };
    *out = sink.items;
    if let Some(err) = &failed {
        return Err(err.clone());
    };
    Ok(())
}
