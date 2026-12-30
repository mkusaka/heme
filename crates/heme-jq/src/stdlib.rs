//! `apps/bjq/stdlib.blood`.
use crate::*;

/// Maximum `until`/`while`/`repeat` steps before a runaway loop becomes a typed fault instead of
/// a hang. For `until`/`while`, this bounds executed steps plus queued DFS states and deferred
/// condition branches combined so wide fan-out loops fault before growing without bound.
pub(crate) const MAX_LOOP_STEPS: u64 = 1000000;

// ---------------------------------------------------------------- walk
#[derive(Debug)]
pub(crate) struct WalkListFrame {
    pub items: Vec<Value>,
    pub at: u64,
    pub max_child_ub: u64,
    pub res: Vec<Value>,
}

#[derive(Debug)]
pub(crate) struct WalkObjFrame {
    pub keys: Vec<Str>,
    pub values: Vec<Value>,
    pub at: u64,
    pub max_child_ub: u64,
    pub acc: ObjAccum,
}

#[derive(Debug)]
pub(crate) enum WalkPostFrame {
    List(WalkListFrame),
    Obj(WalkObjFrame),
}

pub(crate) fn drop_walk_post_frames(frames: Vec<WalkPostFrame>) {
    let mut fs = frames;
    while !fs.is_empty() {
        let f = fs.pop().expect("pop of an empty buffer");
        match f {
            WalkPostFrame::List(lf) => {
                drop_value_iter(Value::List(lf.items));
                drop_value_iter(Value::List(lf.res));
            }
            WalkPostFrame::Obj(of) => {
                drop_value_iter(object_of(of.keys, of.values));
                drop_value_iter(of.acc.into_value());
            }
        }
    }
}

pub(crate) fn walk_list_frame(
    items: Vec<Value>,
    at: u64,
    max_child_ub: u64,
    res: Vec<Value>,
) -> WalkPostFrame {
    WalkPostFrame::List(WalkListFrame {
        items,
        at,
        max_child_ub,
        res,
    })
}

pub(crate) fn walk_obj_frame(
    keys: Vec<Str>,
    values: Vec<Value>,
    at: u64,
    max_child_ub: u64,
    acc: ObjAccum,
) -> WalkPostFrame {
    WalkPostFrame::Obj(WalkObjFrame {
        keys,
        values,
        at,
        max_child_ub,
        acc,
    })
}

pub(crate) fn max_bound_var_depth(ast: &Ast) -> Result<u64, Fault> {
    let mut max_d = 0u64;
    for b in ast.vars.iter() {
        if has_depth_at_least(&b.value, FAST_WALK_DEPTH) {
            let (cv, d) = check_owned_depth_measured(clone_value(&b.value), MAX_TREE_DEPTH)?;
            drop_value_iter(cv);
            if d > max_d {
                max_d = d;
            }
        }
    }
    for fr in ast.frames.iter() {
        for val in fr.vars.iter() {
            if has_depth_at_least(val, FAST_WALK_DEPTH) {
                let (cv, d) = check_owned_depth_measured(clone_value(val), MAX_TREE_DEPTH)?;
                drop_value_iter(cv);
                if d > max_d {
                    max_d = d;
                }
            }
        }
    }
    Ok(max_d)
}

pub(crate) fn leaf_depth_ub(v: &Value) -> u64 {
    match v {
        Value::List(..) | Value::Object { .. } => 1,
        _ => 0,
    }
}

/// How many outputs of `f` the parent of a walked value uses. jq rebuilds an object with
/// `map_values(w)`, which stops at the first, and an array with `map(w)`, which takes them all.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WalkWant {
    First,
    All,
}

pub(crate) fn apply_walk(
    ast: &mut Ast,
    f: NodeId,
    v: Value,
    want: WalkWant,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(want, WalkWant::All) || !multiple(&ast.flow, f) {
        eval_owned_into(ast, f, v, out)?;
        return Ok(());
    }
    let mut holder = vec![v];
    let end_5__ = { first_by_into(ast, f, &holder[0], out) };
    drain_buf_iter(&mut holder);
    end_5__
}

/// What the innermost open container wants, or `root` when there is none.
pub(crate) fn walk_want(frames: &Vec<WalkPostFrame>, root: WalkWant) -> WalkWant {
    if frames.is_empty() {
        return root;
    }
    if matches!(frames[frames.len() - 1], WalkPostFrame::Obj(_)) {
        WalkWant::First
    } else {
        WalkWant::All
    }
}

/// Enforces `MAX_TREE_DEPTH` on `cur_in` (whose height upper bound is `in_ub`) BEFORE exposing it
/// to `f`, then runs `f` as far as `want` asks and returns a sound height upper bound over every
/// value pushed to `produced`, which keeps the values made before a fault.
pub(crate) fn eval_walk_node(
    ast: &mut Ast,
    f: NodeId,
    cur_in: Value,
    in_ub_arg: u64,
    env_max_d: u64,
    outer_ub: u64,
    want: WalkWant,
    produced: &mut Vec<Value>,
) -> Result<u64, Fault> {
    let mut in_ub = in_ub_arg;
    let ready = if in_ub > MAX_TREE_DEPTH {
        let (cv, exact_d) = check_owned_depth_measured(cur_in, MAX_TREE_DEPTH)?;
        in_ub = exact_d;
        cv
    } else {
        cur_in
    };
    if matches!(ast.nodes[f.raw as usize], Node::Identity) {
        produced.push_grown(ready);
        if in_ub > ast.max_depth_ub {
            ast.max_depth_ub = in_ub;
        }
        return Ok(in_ub);
    }
    let m_ub = if in_ub > env_max_d { in_ub } else { env_max_d };
    let base_ub = if m_ub > FAST_WALK_DEPTH {
        m_ub
    } else {
        FAST_WALK_DEPTH
    };
    ast.max_depth_ub = base_ub;
    if let Err(err) = apply_walk(ast, f, ready, want, produced) {
        if outer_ub > ast.max_depth_ub {
            ast.max_depth_ub = outer_ub;
        }
        return Err(err.clone());
    }
    let post_ub = ast.max_depth_ub;
    if outer_ub > ast.max_depth_ub {
        ast.max_depth_ub = outer_ub;
    }
    if produced.is_empty() {
        return Ok(0);
    }
    let mut max_out_ub = 0u64;
    let mut i = 0u64;
    while i < produced.len() as u64 {
        let shallow_ub = match &produced[i as usize] {
            Value::Null | Value::Bool(..) | Value::Number(..) | Value::Str(..) => 0u64,
            Value::List(items) => {
                if items.is_empty() {
                    1
                } else if !has_depth_at_least(&produced[i as usize], FAST_WALK_DEPTH) {
                    FAST_WALK_DEPTH - 1
                } else {
                    MAX_TREE_DEPTH + 1
                }
            }
            Value::Object(JsonObj { keys, .. }) => {
                if keys.is_empty() {
                    1
                } else if !has_depth_at_least(&produced[i as usize], FAST_WALK_DEPTH) {
                    FAST_WALK_DEPTH - 1
                } else {
                    MAX_TREE_DEPTH + 1
                }
            }
        };
        let resolved_ub = if shallow_ub <= MAX_TREE_DEPTH {
            shallow_ub
        } else if env_max_d <= in_ub && post_ub == base_ub && base_ub < MAX_TREE_DEPTH {
            base_ub
        } else {
            let elem = take_slot(produced, i);
            let (cv, exact_d) = match check_owned_depth_measured(elem, MAX_TREE_DEPTH) {
                Ok(v) => v,
                Err(err) => {
                    drain_buf_iter(produced);
                    return Err(err);
                }
            };
            put_slot(produced, i, cv);
            exact_d
        };
        if resolved_ub > max_out_ub {
            max_out_ub = resolved_ub;
        }
        if resolved_ub > ast.max_depth_ub {
            ast.max_depth_ub = resolved_ub;
        }
        i += 1;
    }
    Ok(max_out_ub)
}

/// Unpacks a non-empty container into `frames` AFTER dropping `v` so `take_slot_null` mutates with
/// `rc == 1` (zero COW deep-clones), pushing the next value onto `handoff`.
/// Returns `0` for leaf, `1` to descend, `2` if `frames.len() >= MAX_TREE_DEPTH`.
pub(crate) fn step_walk_down(
    mut v: Value,
    lbox: &mut Vec<Vec<Value>>,
    kbox: &mut Vec<Vec<Str>>,
    frames: &mut Vec<WalkPostFrame>,
    handoff: &mut Vec<Value>,
) -> u8 {
    let kind: u8 = match &mut v {
        Value::List(items) => {
            let items = rt::deep::take(items);
            lbox.push_grown(items);
            1
        }
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let ks = obj.keys;
            let vs = obj.values;
            kbox.push_grown(ks);
            lbox.push_grown(vs);
            2
        }
        Value::Null => {
            handoff.push_grown(Value::Null);
            0
        }
        Value::Bool(value) => {
            let value = *value;
            handoff.push_grown(Value::Bool(value));
            0
        }
        Value::Number(value) => {
            let value = rt::deep::take(value);
            handoff.push_grown(Value::Number(value));
            0
        }
        Value::Str(value) => {
            let value = rt::deep::take(value);
            handoff.push_grown(Value::Str(value));
            0
        }
    };
    if kind == 0 {
        return 0;
    }
    if kind == 1 {
        let mut b = lbox.pop().expect("pop of an empty buffer");
        if b.is_empty() {
            handoff.push_grown(list_of(b));
            return 0;
        }
        if frames.len() as u64 >= MAX_TREE_DEPTH {
            drop_value_iter(list_of(b));
            return 2;
        }
        let first = take_slot_null(&mut b, 0);
        frames.push_grown(walk_list_frame(b, 1, 0, Vec::new()));
        handoff.push_grown(first);
        return 1;
    }
    let ks = kbox.pop().expect("pop of an empty buffer");
    let mut vs = lbox.pop().expect("pop of an empty buffer");
    if ks.is_empty() {
        handoff.push_grown(object_of(ks, vs));
        return 0;
    }
    if frames.len() as u64 >= MAX_TREE_DEPTH {
        drop_object_buffers(ks, vs);
        return 2;
    }
    let first = take_slot_null(&mut vs, 0);
    frames.push_grown(walk_obj_frame(ks, vs, 1, 0, ObjAccum::new()));
    handoff.push_grown(first);
    1
}

pub(crate) fn walk_deep(
    ast: &mut Ast,
    f: NodeId,
    start: Value,
    want: WalkWant,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let outer_ub = ast.max_depth_ub;
    let env_max_d = match max_bound_var_depth(ast) {
        Ok(v) => v,
        Err(err) => {
            drop_value_iter(start);
            return Err(err.clone());
        }
    };
    let mut frames: Vec<WalkPostFrame> = Vec::new();
    let mut lbox: Vec<Vec<Value>> = Vec::new();
    let mut kbox: Vec<Vec<Str>> = Vec::new();
    let mut handoff = Vec::new();
    let mut cur = start;
    let mut produced = Vec::new();
    let res: Option<Fault> = match 'try_7: {
        loop {
            let code = step_walk_down(cur, &mut lbox, &mut kbox, &mut frames, &mut handoff);
            cur = Value::Null;
            if code == 2 {
                break 'try_7 Err(runtime("Path too deep"));
            }
            if code == 1 {
                cur = handoff.pop().expect("pop of an empty buffer");
                continue;
            }
            let leaf_val = handoff.pop().expect("pop of an empty buffer");
            let leaf_ub = leaf_depth_ub(&leaf_val);
            let mut prod_ub = match eval_walk_node(
                ast,
                f,
                leaf_val,
                leaf_ub,
                env_max_d,
                outer_ub,
                walk_want(&frames, want),
                &mut produced,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            let mut stepped = false;
            while !frames.is_empty() {
                let frame = frames.pop().expect("pop of an empty buffer");
                match frame {
                    WalkPostFrame::List(lf) => {
                        let mut b = lf.items;
                        let at = lf.at;
                        let mut max_c = lf.max_child_ub;
                        let mut dst = lf.res;
                        let had_items = !produced.is_empty();
                        move_buf_into(produced, &mut dst);
                        if had_items && prod_ub > max_c {
                            max_c = prod_ub;
                        }
                        if at < b.len() as u64 {
                            let next = take_slot_null(&mut b, at);
                            frames.push_grown(walk_list_frame(b, at + 1, max_c, dst));
                            cur = next;
                            produced = Vec::new();
                            stepped = true;
                            break;
                        }
                        drop_value_iter(list_of(b));
                        let rebuilt_ub = if dst.is_empty() { 1u64 } else { max_c + 1 };
                        let rebuilt = list_of(dst);
                        produced = Vec::new();
                        prod_ub = match eval_walk_node(
                            ast,
                            f,
                            rebuilt,
                            rebuilt_ub,
                            env_max_d,
                            outer_ub,
                            walk_want(&frames, want),
                            &mut produced,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                    }
                    WalkPostFrame::Obj(of) => {
                        let ks = of.keys;
                        let mut vs = of.values;
                        let at = of.at;
                        let mut max_c = of.max_child_ub;
                        let mut a = of.acc;
                        if !produced.is_empty() {
                            a.set(
                                &ks[(at - 1) as usize],
                                produced.pop().expect("pop of an empty buffer"),
                            );
                            if prod_ub > max_c {
                                max_c = prod_ub;
                            }
                        }
                        if at < ks.len() as u64 {
                            let next = take_slot_null(&mut vs, at);
                            frames.push_grown(walk_obj_frame(ks, vs, at + 1, max_c, a));
                            cur = next;
                            produced = Vec::new();
                            stepped = true;
                            break;
                        }
                        drop_object_buffers(ks, vs);
                        let rebuilt_ub = if a.keys.is_empty() { 1u64 } else { max_c + 1 };
                        let rebuilt = a.into_value();
                        produced = Vec::new();
                        prod_ub = match eval_walk_node(
                            ast,
                            f,
                            rebuilt,
                            rebuilt_ub,
                            env_max_d,
                            outer_ub,
                            walk_want(&frames, want),
                            &mut produced,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                    }
                }
            }
            if !stepped {
                break;
            }
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(err.clone()),
    };
    if outer_ub > ast.max_depth_ub {
        ast.max_depth_ub = outer_ub;
    }
    if frames.is_empty() {
        move_buf_into(produced, out);
    } else {
        drain_buf_iter(&mut produced);
    }
    drain_buf_iter(&mut handoff);
    drop_walk_post_frames(frames);
    if let Some(err) = &res {
        return Err(err.clone());
    };
    Ok(())
}

pub(crate) fn walk_into_at(
    ast: &mut Ast,
    f: NodeId,
    v: &Value,
    depth: u64,
    want: WalkWant,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if depth >= FAST_WALK_DEPTH {
        walk_deep(ast, f, clone_value(v), want, out)?;
        return Ok(());
    }
    let rebuilt: Value = match v {
        Value::Object(JsonObj { keys, values, .. }) => {
            let mut acc: ObjAccum = ObjAccum::new();
            for i in 0..keys.len() as u64 {
                let mut child: Vec<Value> = Vec::new();
                if let Err(err) = walk_into_at(
                    ast,
                    f,
                    &values[i as usize],
                    depth + 1,
                    WalkWant::First,
                    &mut child,
                ) {
                    drain_buf_iter(&mut child);
                    drop_value_iter(acc.into_value());
                    return Err(err);
                }
                if !child.is_empty() {
                    acc.set(
                        &keys[i as usize],
                        child.pop().expect("pop of an empty buffer"),
                    );
                }
            }
            guard_container_depth(ast, acc.into_value(), 1)?
        }
        Value::List(items) => {
            let mut res: Vec<Value> = Vec::new();
            for i in 0..items.len() as u64 {
                if let Err(err) = walk_into_at(
                    ast,
                    f,
                    &items[i as usize],
                    depth + 1,
                    WalkWant::All,
                    &mut res,
                ) {
                    drain_buf_iter(&mut res);
                    return Err(err);
                }
            }
            guard_container_depth(ast, Value::List(res), 1)?
        }
        other => clone_value(other),
    };
    apply_walk(ast, f, rebuilt, want, out)
}

/// Checks `MAX_TREE_DEPTH` on any root outputs `walk` pushed (including pre-fault outputs kept for
/// an enclosing `try`) before re-raising a held fault, so a failing depth check also discards any
/// held `error(v)` payload instead of leaving it on `ast.error_values`.
pub(crate) fn finish_walk_outputs(
    ast: &mut Ast,
    out: &mut Vec<Value>,
    before: u64,
    held: &mut Option<HeldFault>,
) -> Result<(), Fault> {
    if ast.max_depth_ub >= MAX_TREE_DEPTH {
        check_buf_depths_tracked(ast, out, before, MAX_TREE_DEPTH)?;
    }
    raise_held(ast, held)
}

pub(crate) fn walk_into(
    ast: &mut Ast,
    f: NodeId,
    v: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let before = out.len() as u64;
    let mut held: Option<HeldFault> = match 'try_12: {
        if has_depth_at_least(v, FAST_WALK_DEPTH) {
            match walk_deep(ast, f, clone_value(v), WalkWant::All, out) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
        } else {
            match walk_into_at(ast, f, v, 0, WalkWant::All, out) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(hold_fault(ast, err)),
    };
    finish_walk_outputs(ast, out, before, &mut held)
}

pub(crate) fn walk_owned_into(
    ast: &mut Ast,
    arg: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let before = out.len() as u64;
    let mut held: Option<HeldFault> = match 'try_13: {
        if has_depth_at_least(&input, FAST_WALK_DEPTH) {
            match walk_deep(ast, arg, input, WalkWant::All, out) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
        } else {
            match walk_into_at(ast, arg, &input, 0, WalkWant::All, out) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(err) => Some(hold_fault(ast, err)),
    };
    finish_walk_outputs(ast, out, before, &mut held)
}

pub(crate) fn walk_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    walk_into(ast, arg, input, out)
}

// ---------------------------------------------------------------- numbers and strings (extras)
pub(crate) fn abs_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            // jq's `abs` is `if . < 0 then - . else . end`: non-negative values (including `-0.0`)
            // stay as written, and negative values negate lexically via `negated_number`.
            if matches!(
                number_cmp(&value.text, "0", OrderRule::Total),
                Ordering::Less
            ) {
                out.push_grown(negated_number(&value.text));
                Ok(())
            } else {
                out.push_grown(Value::Number(value.clone()));
                Ok(())
            }
        }
        Value::Null | Value::Bool(..) => Err(runtime(&rt::text(&[
            &describe(input),
            &" cannot be negated",
        ]))),
        _ => {
            out.push_grown(clone_value(input));
            Ok(())
        }
    }
}

pub(crate) fn floor_into(
    input: &Value,
    ceil_mode: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            let x: f64 = text_f64(&value.text);
            let r: f64 = if ceil_mode { x.ceil() } else { x.floor() };
            out.push_grown(number_of(r));
            Ok(())
        }
        other => Err(runtime(&rt::text(&[&describe(other), &" number required"]))),
    }
}

pub(crate) fn round_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Number(value) => {
            let x: f64 = text_f64(&value.text);
            out.push_grown(number_of(x.round()));
            Ok(())
        }
        other => Err(runtime(&rt::text(&[&describe(other), &" number required"]))),
    }
}

pub(crate) fn explode_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::Str(value) => {
            let mut res: Vec<Value> = Vec::new();
            let mut i: u64 = 0;
            while i < value.len() as u64 {
                let cp: u32 = rt::text::scalar_at(value, i);
                res.push_grown(Value::Number(Number {
                    text: u64_text(cp as u64),
                }));
                i = i + rt::text::scalar_len(value.as_bytes()[i as usize]);
            }
            out.push_grown(Value::List(res));
            Ok(())
        }
        _ => Err(runtime("explode input must be a string")),
    }
}

pub(crate) fn implode_into(input: &Value, out: &mut Vec<Value>) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            let mut b: Bytes = Bytes::with_capacity(items.len());
            for i in 0..items.len() as u64 {
                match &items[i as usize] {
                    Value::Number(value) => {
                        let cp: f64 = text_f64(&value.text);
                        // jq truncates floats toward zero and maps NaN, negatives, > 0x10FFFF,
                        // and UTF-16 surrogates (0xD800..=0xDFFF) to U+FFFD rather than failing.
                        if cp.is_nan() {
                            return Err(runtime(
                                "number (null) can't be imploded, unicode codepoint needs to be numeric",
                            ));
                        }
                        let scalar: u32 = if cp <= -1.0 || cp >= 1114112.0 {
                            65533
                        } else {
                            let ci: i64 = cp as i64;
                            if ci < 0 || ci > 1114111 || is_surrogate(ci as u32) {
                                65533
                            } else {
                                ci as u32
                            }
                        };
                        rt::push_bytes(&mut b, rt::text::from_scalar(scalar).as_bytes());
                    }
                    other => {
                        return Err(runtime(&rt::text(&[
                            &describe(other),
                            &" can't be imploded, unicode codepoint needs to be numeric",
                        ])));
                    }
                }
            }
            out.push_grown(Value::Str(bytes_to_str(&b).unwrap_or_default()));
            Ok(())
        }
        _ => Err(runtime("implode input must be an array")),
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TrimSide {
    Both,
    Left,
    Right,
}

pub(crate) fn is_jq_ws3(b0: u8, b1: u8, b2: u8) -> bool {
    if b0 == 0xE1 {
        return b1 == 0x9A && b2 == 0x80;
    }
    if b0 == 0xE2 {
        if b1 == 0x80 {
            return (b2 >= 0x80 && b2 <= 0x8A) || b2 == 0xA8 || b2 == 0xA9 || b2 == 0xAF;
        }
        return b1 == 0x81 && b2 == 0x9F;
    }
    b0 == 0xE3 && b1 == 0x80 && b2 == 0x80
}

pub(crate) fn jq_ws_prefix_len(s: &str, at: u64) -> u64 {
    if at >= s.len() as u64 {
        return 0;
    }
    let b0 = s.as_bytes()[at as usize];
    if b0 == b' ' || (b0 >= b'\t' && b0 <= b'\r') {
        return 1;
    }
    if b0 < 0x80 {
        return 0;
    }
    if b0 == 0xC2 && at + 2 <= s.len() as u64 {
        let b1 = s.as_bytes()[(at + 1) as usize];
        if b1 == 0x85 || b1 == 0xA0 {
            return 2;
        }
    }
    if at + 3 <= s.len() as u64
        && is_jq_ws3(
            b0,
            s.as_bytes()[(at + 1) as usize],
            s.as_bytes()[(at + 2) as usize],
        )
    {
        return 3;
    }
    0
}

pub(crate) fn jq_ws_suffix_len(s: &str, floor: u64, end: u64) -> u64 {
    if end <= floor {
        return 0;
    }
    let last = s.as_bytes()[(end - 1) as usize];
    if last == b' ' || (last >= b'\t' && last <= b'\r') {
        return 1;
    }
    if last < 0x80 {
        return 0;
    }
    if end - floor >= 2
        && s.as_bytes()[(end - 2) as usize] == 0xC2
        && (last == 0x85 || last == 0xA0)
    {
        return 2;
    }
    if end - floor >= 3
        && is_jq_ws3(
            s.as_bytes()[(end - 3) as usize],
            s.as_bytes()[(end - 2) as usize],
            last,
        )
    {
        return 3;
    }
    0
}

/// `trim`, `ltrim` and `rtrim`: strips Unicode `White_Space` scalars (`jvp_codepoint_is_whitespace`).
pub(crate) fn trim_into(input: &Value, side: TrimSide, out: &mut Vec<Value>) -> Result<(), Fault> {
    let Value::Str(value) = input else {
        return Err(runtime("trim input must be a string"));
    };
    let mut start = 0u64;
    if !matches!(side, TrimSide::Right) {
        loop {
            let w = jq_ws_prefix_len(value, start);
            if w == 0 {
                break;
            }
            start += w;
        }
    }
    let mut end = value.len() as u64;
    if !matches!(side, TrimSide::Left) {
        loop {
            let w = jq_ws_suffix_len(value, start, end);
            if w == 0 {
                break;
            }
            end -= w;
        }
    }
    if start == 0 && end == value.len() as u64 {
        out.push_grown(Value::Str(rt::owned(&value)));
        return Ok(());
    }
    out.push_grown(Value::Str(Str::from(&value[start as usize..end as usize])));
    Ok(())
}
