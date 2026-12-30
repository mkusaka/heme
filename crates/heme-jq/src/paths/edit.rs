//! `apps/bjq/paths/edit.blood`.
use crate::*;

/// Keep non-scalar key values intact until their parent is known. In
/// particular a list is a subarray search on a list, but an error on null.
pub(crate) fn dynamic_step(key: &Value) -> PathStep {
    match key {
        Value::Str(value) => PathStep::Key(rt::owned(&value)),
        Value::Number(value) => number_step(&value.text),
        Value::Object(JsonObj { keys, values, .. }) => match slice_step_of(key, keys, values) {
            Ok(v) => v,
            Err(Fault { .. }) => PathStep::Raw(clone_value(key)),
        },
        _ => PathStep::Raw(clone_value(key)),
    }
}

pub(crate) fn bad_subscript(owner: &Value, key: &Value) -> Fault {
    if matches!(key, Value::Object(_))
        && matches!(owner, Value::List(_) | Value::Str(_) | Value::Null)
    {
        return runtime("Array/string slice indices must be integers");
    }
    bad_index_fault(owner, key)
}

pub(crate) fn raw_subscript(owner: &Value, key: &Value) -> Result<Value, Fault> {
    if let Value::List(items) = owner
        && matches!(key, Value::List(_))
    {
        return Ok(hit_array(&array_indices(items, key)));
    }
    if matches!(owner, Value::Null) && matches!(key, Value::Object(_)) {
        return Ok(Value::Null);
    }
    Err(bad_subscript(owner, key))
}

pub(crate) fn path_value_null(steps: &[PathStep], start: u64) -> Result<Value, Fault> {
    for i in start..steps.len() as u64 {
        if let PathStep::Raw(key) = &steps[i as usize] {
            let _ = raw_subscript(&Value::Null, key)?;
        }
    }
    Ok(Value::Null)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PathLookup {
    Hit(u64),
    Miss,
    Tail,
}

pub(crate) fn path_lookup_step(v: &Value, step: &PathStep) -> Result<PathLookup, Fault> {
    match step {
        PathStep::Key(name) => match v {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => Ok(PathLookup::Hit(i)),
                None => Ok(PathLookup::Miss),
            },
            _ => {
                fail_field(v, name)?;
                Ok(PathLookup::Miss)
            }
        },
        PathStep::Idx { at: index, .. } => match v {
            Value::List(items) => match resolve_index(items.len() as u64, *index) {
                Some(i) => Ok(PathLookup::Hit(i)),
                None => Ok(PathLookup::Miss),
            },
            _ => {
                fail_index_step(v, step)?;
                Ok(PathLookup::Miss)
            }
        },
        PathStep::NaN => {
            fail_index_nan(v)?;
            Ok(PathLookup::Miss)
        }
        _ => Ok(PathLookup::Tail),
    }
}

pub(crate) fn path_value_tail(v: &Value, steps: &[PathStep], at: u64) -> Result<Value, Fault> {
    let mut got = Vec::new();
    match &steps[at as usize] {
        PathStep::Raw(key) => got.push_grown(raw_subscript(v, key)?),
        PathStep::Range { start, end, raw } => {
            slice_into_raw(v, *start, *end, raw, false, &mut got)?
        }
        _ => return Ok(Value::Null),
    }
    let mut node = got.pop().expect("pop of an empty buffer");
    for i in at + 1..steps.len() as u64 {
        node = read_child(node, &steps[i as usize])?;
    }
    Ok(node)
}

pub(crate) fn path_value_deep(v: &Value, steps: &[PathStep], at: u64) -> Result<Value, Fault> {
    if at >= steps.len() as u64 {
        return Ok(clone_value(v));
    }
    if matches!(v, Value::Null) {
        return path_value_null(steps, at);
    }
    let empty: &[Value] = &[];
    let mut slices: Vec<&[Value]> = Vec::new();
    let mut slot: u64 = 0;
    let mut pos: u64 = at;
    match path_lookup_step(v, &steps[pos as usize])? {
        PathLookup::Hit(i) => {
            let root_s = match v {
                Value::Object(obj) => &obj.values[..obj.values.len()],
                Value::List(items) => &items[..items.len()],
                _ => empty,
            };
            slices.push_grown(root_s);
            slot = i;
            pos += 1;
        }
        PathLookup::Miss => return path_value_null(steps, pos + 1),
        PathLookup::Tail => return path_value_tail(v, steps, pos),
    }
    while pos < steps.len() as u64 {
        let top = slices[slices.len() - 1];
        if matches!(top[slot as usize], Value::Null) {
            return path_value_null(steps, pos);
        }
        match path_lookup_step(&top[slot as usize], &steps[pos as usize])? {
            PathLookup::Hit(i) => {
                let next_s = match &top[slot as usize] {
                    Value::Object(obj) => &obj.values[..obj.values.len()],
                    Value::List(items) => &items[..items.len()],
                    _ => empty,
                };
                slices.push_grown(next_s);
                slot = i;
                pos += 1;
            }
            PathLookup::Miss => return path_value_null(steps, pos + 1),
            PathLookup::Tail => return path_value_tail(&top[slot as usize], steps, pos),
        }
    }
    let last = slices[slices.len() - 1];
    Ok(clone_value(&last[slot as usize]))
}

pub(crate) fn path_value_bounded(
    v: &Value,
    steps: &[PathStep],
    at: u64,
    rem: u64,
) -> Result<Value, Fault> {
    if at >= steps.len() as u64 {
        return Ok(clone_value(v));
    }
    if matches!(v, Value::Null) {
        return path_value_null(steps, at);
    }
    if rem == 0 {
        return path_value_deep(v, steps, at);
    }
    match &steps[at as usize] {
        PathStep::Key(name) => match v {
            Value::Object(obj) => match json_obj_find_idx(obj, name) {
                Some(i) => path_value_bounded(&obj.values[i as usize], steps, at + 1, rem - 1),
                None => path_value_null(steps, at + 1),
            },
            _ => {
                fail_field(v, name)?;
                Ok(Value::Null)
            }
        },
        PathStep::Idx { at: index, .. } => match v {
            Value::List(items) => match resolve_index(items.len() as u64, *index) {
                Some(i) => path_value_bounded(&items[i as usize], steps, at + 1, rem - 1),
                None => path_value_null(steps, at + 1),
            },
            _ => {
                fail_index_step(v, &steps[at as usize])?;
                Ok(Value::Null)
            }
        },
        PathStep::NaN => {
            fail_index_nan(v)?;
            path_value_null(steps, at + 1)
        }
        _ => path_value_tail(v, steps, at),
    }
}

/// Walk a path by borrow through `.Key`, `.Idx`, and `.NaN`, cloning only the final leaf.
/// Stays allocation-free up to `FAST_WALK_DEPTH` and switches to an iterative borrowed-slice
/// walk so `MAX_TREE_DEPTH` paths use O(1) stack.
pub(crate) fn path_value(v: &Value, steps: &[PathStep], at: u64) -> Result<Value, Fault> {
    path_value_bounded(v, steps, at, FAST_WALK_DEPTH)
}

pub(crate) fn read_child(mut value: Value, step: &PathStep) -> Result<Value, Fault> {
    if matches!(value, Value::Null) && !matches!(step, PathStep::Raw(_)) {
        return Ok(Value::Null);
    }
    match step {
        PathStep::Raw(key) => {
            let res = match raw_subscript(&value, key) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(value);
                    return Err(err);
                }
            };
            drop_value_iter(value);
            Ok(res)
        }
        PathStep::Key(name) => {
            if let Err(err) = fail_field(&value, name) {
                drop_value_iter(value);
                return Err(err);
            }
            let acc = take_object_accum(value);
            let pos_opt = acc.find_pos(name);
            let mut vs = acc.values;
            if let Some(pos) = pos_opt {
                let picked = take_slot(&mut vs, pos);
                drop_value_iter(list_of(vs));
                return Ok(picked);
            }
            drop_value_iter(list_of(vs));
            Ok(Value::Null)
        }
        PathStep::Idx { at, .. } => {
            if let Err(err) = fail_index_step(&value, step) {
                drop_value_iter(value);
                return Err(err);
            }
            match &mut value {
                Value::List(items) => {
                    let items = rt::deep::take(items);
                    let mut b = items;
                    if let Some(pos) = resolve_index(b.len() as u64, *at) {
                        let picked = take_slot(&mut b, pos);
                        drop_value_iter(list_of(b));
                        return Ok(picked);
                    }
                    drop_value_iter(list_of(b));
                    Ok(Value::Null)
                }
                _ => Ok(Value::Null),
            }
        }
        PathStep::NaN => {
            if let Err(err) = fail_index_nan(&value) {
                drop_value_iter(value);
                return Err(err);
            }
            drop_value_iter(value);
            Ok(Value::Null)
        }
        PathStep::Range { start, end, raw } => {
            let mut sliced = Vec::new();
            if let Err(err) = slice_into_raw(&value, *start, *end, raw, false, &mut sliced) {
                drop_value_iter(value);
                return Err(err);
            }
            drop_value_iter(value);
            Ok(sliced.pop().expect("pop of an empty buffer"))
        }
    }
}

/// Every path writer uses the same zipper. A frame owns the parent minus its selected
/// child. Missing slots carry no position and are created only if a replacement arrives.
/// The stack ends at the first null; a missing suffix needs no frames at all.
#[derive(Debug)]
pub(crate) struct MemberFrame {
    pub(crate) acc: ObjAccum,
    pub(crate) pos: Option<u64>,
}

#[derive(Debug)]
pub(crate) struct ElementFrame {
    pub(crate) items: Vec<Value>,
    pub(crate) pos: Option<u64>,
}

#[derive(Debug)]
pub(crate) struct SliceFrame {
    pub(crate) items: Vec<Value>,
    pub(crate) lo: u64,
    pub(crate) hi: u64,
}

#[derive(Debug)]
pub(crate) enum WriteFrame {
    Member(MemberFrame),
    Element(ElementFrame),
    Slice(SliceFrame),
}

/// `delpaths` looks up intermediate nodes but *deletes* the final
/// key. A missing prefix is a no-op; a non-container at the leaf is
/// a different jq error from a failed lookup. `Descend` stops above the keys to delete.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LeafEdit {
    Replace,
    Remove,
    Descend,
}

pub(crate) fn check_removal(parent: &Value, step: &PathStep) -> Result<(), Fault> {
    match parent {
        Value::Object(_) => {
            if matches!(step, PathStep::Key(_)) {
                return Ok(());
            }
            Err(runtime(&rt::text(&[
                &"Cannot delete ",
                &type_name(&path_step_value(step)),
                &" field of object",
            ])))
        }
        Value::List(_) => {
            if matches!(
                step,
                PathStep::Idx { .. } | PathStep::NaN | PathStep::Range { .. }
            ) {
                return Ok(());
            }
            if matches!(step, PathStep::Raw(Value::Object(_))) {
                return Err(runtime("Array/string slice indices must be integers"));
            }
            Err(runtime(&rt::text(&[
                &"Cannot delete ",
                &type_name(&path_step_value(step)),
                &" element of array",
            ])))
        }
        Value::Null => Ok(()),
        _ => Err(runtime(&rt::text(&[
            &"Cannot delete fields from ",
            &type_name(parent),
        ]))),
    }
}

pub(crate) fn take_path(
    base: Value,
    steps: &[PathStep],
    frames: &mut Vec<WriteFrame>,
    mode: LeafEdit,
) -> Result<Value, Fault> {
    if steps.len() as u64 > MAX_TREE_DEPTH {
        drop_value_iter(base);
        return Err(runtime("Path too deep"));
    }
    let mut node = base;
    for i in 0..steps.len() as u64 {
        if matches!(node, Value::Null) {
            break;
        }
        if matches!(mode, LeafEdit::Remove) && i + 1 == steps.len() as u64 {
            if let Err(err) = check_removal(&node, &steps[i as usize]) {
                drop_value_iter(node);
                return Err(err);
            }
        }
        match &steps[i as usize] {
            PathStep::Raw(key) => {
                let is_arr_arr = matches!(node, Value::List(_)) && matches!(key, Value::List(_));
                let err = if is_arr_arr {
                    runtime("Cannot update field at array index of array")
                } else {
                    bad_subscript(&node, key)
                };
                drop_value_iter(node);
                return Err(err);
            }
            PathStep::Key(name) => {
                if let Err(err) = fail_field(&node, name) {
                    drop_value_iter(node);
                    return Err(err);
                }
                let mut acc = take_object_accum(node);
                let pos = acc.find_pos(name);
                match pos {
                    Some(p) => {
                        node = take_slot(&mut acc.values, p);
                    }
                    None => {
                        node = Value::Null;
                    }
                }
                frames.push_grown(WriteFrame::Member(MemberFrame { acc, pos }));
            }
            PathStep::Idx { at, .. } => {
                if let Err(err) = fail_index_step(&node, &steps[i as usize]) {
                    drop_value_iter(node);
                    return Err(err);
                }
                match &mut node {
                    Value::List(items) => {
                        let items = rt::deep::take(items);
                        let mut b = items;
                        let pos = resolve_index(b.len() as u64, *at);
                        match pos {
                            Some(p) => {
                                node = take_slot(&mut b, p);
                            }
                            None => {
                                node = Value::Null;
                            }
                        }
                        frames.push_grown(WriteFrame::Element(ElementFrame { items: b, pos }));
                    }
                    _ => return Err(runtime("Cannot index this value with a number")),
                }
            }
            PathStep::NaN => {
                if let Err(err) = fail_index_nan(&node) {
                    drop_value_iter(node);
                    return Err(err);
                }
                match &mut node {
                    Value::List(items) => {
                        let items = rt::deep::take(items);
                        frames.push_grown(WriteFrame::Element(ElementFrame { items, pos: None }));
                        node = Value::Null;
                    }
                    _ => return Err(runtime("Cannot set array element at NaN index")),
                }
            }
            PathStep::Range { start, end, raw } => {
                if matches!(node, Value::Str(_)) {
                    drop_value_iter(node);
                    if !matches!(mode, LeafEdit::Replace) {
                        return Err(runtime("Cannot delete fields from string"));
                    }
                    return Err(runtime("Cannot update string slices"));
                }
                if let Err(err) = fail_slice_raw(&node, *start, *end, raw) {
                    drop_value_iter(node);
                    return Err(err);
                }
                match &mut node {
                    Value::List(items) => {
                        let items = rt::deep::take(items);
                        let b = items;
                        let n = b.len() as u64 as i64;
                        let lo = resolve_slice_lo(*start, n) as u64;
                        let mut hi = resolve_slice_hi(*end, n) as u64;
                        if hi < lo {
                            hi = lo;
                        }
                        let mut part = Vec::new();
                        buf_reserve(&mut part, hi - lo);
                        for j in lo..hi {
                            part.push_grown(clone_value(&b[j as usize]));
                        }
                        frames.push_grown(WriteFrame::Slice(SliceFrame { items: b, lo, hi }));
                        node = list_of(part);
                    }
                    _ => return Err(runtime("Cannot slice this value")),
                }
            }
        }
    }
    Ok(node)
}

pub(crate) fn check_write_step(step: &PathStep) -> Result<(), Fault> {
    match step {
        PathStep::NaN => Err(runtime("Cannot set array element at NaN index")),
        PathStep::Idx { at, .. } => check_array_index(*at),
        PathStep::Raw(key) => Err(bad_subscript(&Value::Null, key)),
        PathStep::Key(..) | PathStep::Range { .. } => Ok(()),
    }
}

pub(crate) fn pad_and_append(
    items: &mut Vec<Value>,
    step: &PathStep,
    child: Value,
) -> Result<(), Fault> {
    let PathStep::Idx { at, .. } = step else {
        drop_value_iter(child);
        return Err(runtime("Cannot set array element at NaN index"));
    };
    if let Err(err) = check_array_index(*at) {
        drop_value_iter(child);
        return Err(err);
    }
    let target = *at as u64;
    if (items.len() as u64) < target {
        {
            let spare__ = target - items.len() as u64 + 1;
            buf_reserve(items, spare__)
        };
    }
    while (items.len() as u64) < target {
        items.push_grown(Value::Null);
    }
    items.push_grown(child);
    Ok(())
}

pub(crate) fn splice_array(
    mut items: Vec<Value>,
    lo: u64,
    hi: u64,
    child: Option<Value>,
) -> Result<Value, Fault> {
    let insert_opt: Option<Vec<Value>> = match child {
        Some(mut part) => match &mut part {
            Value::List(insert) => {
                let insert = rt::deep::take(insert);
                Some(insert)
            }
            other => {
                let other = rt::deep::take(other);
                drop_value_iter(other);
                drop_value_iter(list_of(items));
                return Err(runtime(
                    "A slice of an array can only be assigned another array",
                ));
            }
        },
        None => None,
    };
    let mut suffix: Vec<Value> = Vec::new();
    if hi < items.len() as u64 {
        buf_reserve(&mut suffix, items.len() as u64 - hi);
        while items.len() as u64 > hi {
            suffix.push_grown(items.pop().expect("pop of an empty buffer"));
        }
    }
    while items.len() as u64 > lo {
        drop_value_iter(items.pop().expect("pop of an empty buffer"));
    }
    match insert_opt {
        Some(insert) => {
            buf_reserve(&mut items, insert.len() as u64 + suffix.len() as u64);
            move_buf_into(insert, &mut items);
        }
        None => {}
    }
    while !suffix.is_empty() {
        items.push_grown(suffix.pop().expect("pop of an empty buffer"));
    }
    Ok(list_of(items))
}

pub(crate) fn wrap_missing(step: &PathStep, child: Value) -> Result<Value, Fault> {
    match step {
        PathStep::Raw(key) => {
            drop_value_iter(child);
            Err(bad_subscript(&Value::Null, key))
        }
        PathStep::Key(name) => Ok(object_of(vec![rt::owned(&name)], vec![child])),
        PathStep::Range { .. } => splice_array(Vec::new(), 0, 0, Some(child)),
        PathStep::Idx { .. } | PathStep::NaN => {
            let mut b = Vec::new();
            pad_and_append(&mut b, step, child)?;
            Ok(list_of(b))
        }
    }
}

pub(crate) fn restore_path(
    steps: &[PathStep],
    frames: &mut Vec<WriteFrame>,
    replacement: Option<Value>,
) -> Result<Value, Fault> {
    let mut result = replacement;
    let untouched = frames.len() < steps.len() && matches!(result, None);
    if frames.len() < steps.len() && !untouched {
        let Some(value) = result else {
            return Ok(Value::Null);
        };
        if !frames.is_empty()
            && let WriteFrame::Element(ef) = &frames[frames.len() - 1]
            && matches!(ef.pos, None)
        {
            if let Err(err) = check_write_step(&steps[frames.len() - 1]) {
                drop_value_iter(value);
                return Err(err);
            }
        }
        for j in frames.len() as u64..steps.len() as u64 {
            if let Err(err) = check_write_step(&steps[j as usize]) {
                drop_value_iter(value);
                return Err(err);
            }
        }
        let mut child = value;
        let mut i = steps.len() as u64;
        while i > frames.len() as u64 {
            i -= 1;
            child = wrap_missing(&steps[i as usize], child)?;
        }
        result = Some(child);
    }
    while !frames.is_empty() {
        let parent = frames.pop().expect("pop of an empty buffer");
        let at = frames.len() as u64;
        // A deletion below an existing null leaves that null in place. A missing
        // member, in contrast, must stay missing even if the filter is `empty`.
        let rebuilt = match parent {
            WriteFrame::Member(frame) => {
                let mut a = frame.acc;
                let pos = frame.pos;
                if let Some(p) = pos {
                    match result {
                        Some(v) => put_slot(&mut a.values, p, v),
                        None => {
                            if untouched {
                                put_slot(&mut a.values, p, Value::Null);
                            } else {
                                close_gap(&mut a.values, p);
                                let ks = a.keys;
                                a.keys = without_name(ks, p);
                                a.rebuild_index();
                            }
                        }
                    }
                } else {
                    match result {
                        Some(v) => {
                            let PathStep::Key(name) = &steps[at as usize] else {
                                return Err(runtime("Invalid path expression"));
                            };
                            a.push_unique(name, v);
                        }
                        None => {}
                    }
                }
                a.into_value()
            }
            WriteFrame::Element(frame) => {
                let mut b = frame.items;
                let pos = frame.pos;
                if let Some(p) = pos {
                    match result {
                        Some(v) => put_slot(&mut b, p, v),
                        None => {
                            if untouched {
                                put_slot(&mut b, p, Value::Null);
                            } else {
                                close_gap(&mut b, p);
                            }
                        }
                    }
                } else {
                    match result {
                        Some(v) => pad_and_append(&mut b, &steps[at as usize], v)?,
                        None => {}
                    }
                }
                list_of(b)
            }
            WriteFrame::Slice(frame) => splice_array(frame.items, frame.lo, frame.hi, result)?,
        };
        result = Some(rebuilt);
    }
    match result {
        Some(value) => Ok(value),
        None => Ok(Value::Null),
    }
}

/// Effective nesting depth added by `steps`: every slice splices into its parent array via
/// [[splice_array]] instead of adding a container level.
pub(crate) fn effective_path_depth(steps: &[PathStep]) -> u64 {
    let mut depth: u64 = 0;
    for i in 0..steps.len() as u64 {
        match steps[i as usize] {
            PathStep::Range { .. } => {}
            PathStep::Key(_) | PathStep::Idx { .. } | PathStep::NaN | PathStep::Raw(_) => {
                depth += 1;
            }
        }
    }
    depth
}

/// Applies `value` along `steps` after the caller has guarded `value` against
/// `MAX_TREE_DEPTH - effective_path_depth(steps)`; `take_path` checks `steps.len()`.
pub(crate) fn edit_path_guarded(
    base: Value,
    steps: &[PathStep],
    value: Option<Value>,
) -> Result<Value, Fault> {
    let mut frames = Vec::new();
    let end_14__ = 'defer_14: {
        let mode = if matches!(value, None) {
            LeafEdit::Remove
        } else {
            LeafEdit::Replace
        };
        let old_leaf = match take_path(base, steps, &mut frames, mode) {
            Ok(v) => v,
            Err(err) => {
                drop_opt_value_iter(value);
                break 'defer_14 Err(err);
            }
        };
        drop_value_iter(old_leaf);
        restore_path(steps, &mut frames, value)
    };
    drop_write_frames_iter(&mut frames);
    end_14__
}

pub(crate) fn edit_path(
    base: Value,
    steps: &[PathStep],
    value: Option<Value>,
) -> Result<Value, Fault> {
    if steps.len() as u64 > MAX_TREE_DEPTH {
        drop_value_iter(base);
        drop_opt_value_iter(value);
        return Err(runtime("Path too deep"));
    }
    let checked: Option<Value> = match value {
        Some(v) => {
            let eff_steps = effective_path_depth(steps);
            let lim = MAX_TREE_DEPTH - eff_steps;
            let over = if lim < FAST_WALK_DEPTH {
                has_depth_at_least(&v, lim + 1)
            } else {
                false
            };
            if over {
                drop_value_iter(base);
                drop_value_iter(v);
                return Err(runtime("Path too deep"));
            }
            if lim >= FAST_WALK_DEPTH && has_depth_at_least(&v, FAST_WALK_DEPTH) {
                let cv = match check_owned_depth(v, lim) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_value_iter(base);
                        return Err(err);
                    }
                };
                Some(cv)
            } else {
                Some(v)
            }
        }
        None => None,
    };
    edit_path_guarded(base, steps, checked)
}

pub(crate) fn path_set(v: Value, steps: &[PathStep], at: u64, x: Value) -> Result<Value, Fault> {
    edit_path(v, &steps[at as usize..steps.len()], Some(x))
}

pub(crate) fn path_del(v: Value, steps: &[PathStep], at: u64) -> Result<Value, Fault> {
    edit_path(v, &steps[at as usize..steps.len()], None)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StepOrder {
    Less,
    Equal,
    Greater,
    /// NaN ties stop comparison immediately; `sorted_paths`'s stable sort keeps deterministic input order.
    NaNTie,
}

/// jq's order on two path steps: the order of the values they are written as. Two NaNs stop
/// comparison immediately (matching jq's `jv_cmp`) so later steps do not reorder NaN paths.
pub(crate) fn step_order(a: &PathStep, b: &PathStep) -> StepOrder {
    if let PathStep::Key(name) = a
        && let PathStep::Key(other) = b
    {
        return match rt::text::cmp(name, other) {
            Ordering::Less => StepOrder::Less,
            Ordering::Equal => StepOrder::Equal,
            Ordering::Greater => StepOrder::Greater,
        };
    }
    if let PathStep::Idx { at, spelling } = a
        && let PathStep::Idx {
            at: other,
            spelling: other_spelling,
        } = b
    {
        if *at < *other {
            return StepOrder::Less;
        }
        if *at > *other {
            return StepOrder::Greater;
        }
        if matches!(spelling, None) && matches!(other_spelling, None) {
            return StepOrder::Equal;
        }
    }
    if matches!(a, PathStep::NaN) && matches!(b, PathStep::NaN) {
        return StepOrder::NaNTie;
    }
    let va = path_step_value(a);
    let vb = path_step_value(b);
    let ord: StepOrder = match value_cmp_at(&va, &vb, 0, OrderRule::Relation) {
        Ordering::Equal => StepOrder::Equal,
        Ordering::Greater => StepOrder::Greater,
        Ordering::Less => {
            if matches!(
                value_cmp_at(&vb, &va, 0, OrderRule::Relation),
                Ordering::Less
            ) {
                StepOrder::NaNTie
            } else {
                StepOrder::Less
            }
        }
    };
    drop_value_iter(va);
    drop_value_iter(vb);
    ord
}

/// jq's `==` on two path steps. NaN ties in [[step_order]] but never equals itself,
/// so two slices with a NaN bound stay separate deletions.
pub(crate) fn step_eq(a: &PathStep, b: &PathStep) -> bool {
    if let PathStep::Key(name) = a
        && let PathStep::Key(other) = b
    {
        return name == other;
    }
    if let PathStep::Idx { at, spelling } = a
        && let PathStep::Idx {
            at: other,
            spelling: other_spelling,
        } = b
    {
        if *at != *other {
            return false;
        }
        if matches!(spelling, None) && matches!(other_spelling, None) {
            return true;
        }
    }
    let va = path_step_value(a);
    let vb = path_step_value(b);
    let eq = value_eq(&va, &vb);
    drop_value_iter(va);
    drop_value_iter(vb);
    eq
}

/// How many leading steps two paths share.
pub(crate) fn shared_steps(a: &Path, b: &Path) -> u64 {
    let n = (a.steps.len() as u64).min(b.steps.len() as u64);
    for i in 0..n {
        if !step_eq(&a.steps[i as usize], &b.steps[i as usize]) {
            return i;
        }
    }
    n
}

pub(crate) fn path_cmp(a: &Path, b: &Path) -> Ordering {
    for i in 0..(a.steps.len() as u64).min(b.steps.len() as u64) {
        match step_order(&a.steps[i as usize], &b.steps[i as usize]) {
            StepOrder::Less => return Ordering::Less,
            StepOrder::Greater => return Ordering::Greater,
            StepOrder::NaNTie => return Ordering::Equal,
            StepOrder::Equal => {}
        }
    }
    (a.steps.len() as u64).cmp(&(b.steps.len() as u64))
}

/// `paths` in jq's order, without those an earlier path already covers: deleting a prefix
/// deletes everything below it, and jq never looks there.
pub(crate) fn sorted_paths(mut paths: Vec<Path>) -> Vec<Path> {
    rt::sure(rt::vec_::sort_by(
        &mut paths,
        |a, b| -> Result<_, std::convert::Infallible> { Ok(path_cmp(a, b)) },
    ));
    let mut kept = 0u64;
    for i in 0..paths.len() as u64 {
        if kept != 0
            && shared_steps(&paths[(kept - 1) as usize], &paths[i as usize])
                == paths[(kept - 1) as usize].steps.len() as u64
        {
            continue;
        }
        if kept != i {
            paths.swap(kept as usize, i as usize);
        }
        kept += 1;
    }
    paths.truncate(kept as usize);
    paths
}

/// One container `delete_paths` is inside: `ordered[next..end]` are the paths below it still to
/// apply, `at` is the step that names its keys, and `frames` put it back into its parent.
#[derive(Debug)]
pub(crate) struct DeletionLevel {
    pub(crate) at: u64,
    pub(crate) next: u64,
    pub(crate) end: u64,
    pub(crate) leaves: Vec<u64>,
    pub(crate) frames: Vec<WriteFrame>,
}

/// jq's `delpaths`. At each container the deletions below its keys run first, in key order, then
/// its own keys go all at once against what is left: a slice edited by a longer path has already
/// shrunk when `.[:-1]` or `.[-1]` is resolved. The levels are explicit, so a deep document
/// cannot overflow the native stack.
pub(crate) fn delete_paths(base: Value, paths: Vec<Path>) -> Result<Value, Fault> {
    for path in paths.iter() {
        if path.steps.len() as u64 > MAX_TREE_DEPTH {
            drop_value_iter(base);
            return Err(runtime("Path too deep"));
        }
    }
    let ordered = sorted_paths(paths);
    if ordered.len() == 1 {
        return path_del(base, &ordered[0].steps, 0);
    }
    let mut node = base;
    let mut levels = vec![DeletionLevel {
        at: 0,
        next: 0,
        end: ordered.len() as u64,
        frames: Vec::new(),
        leaves: Vec::new(),
    }];
    let end_19__ = 'defer_19: {
        while !levels.is_empty() {
            let mut level = levels.pop().expect("pop of an empty buffer");
            let at = level.at;
            let first = level.next;
            if first == level.end {
                let end_21__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    rt::Jump,
                > = 'defer_21: {
                    node = match remove_keys(
                        std::mem::replace(&mut node, Value::Null),
                        &ordered,
                        &level.leaves,
                        at,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                    };
                    if !levels.is_empty() {
                        let from = levels[levels.len() - 1].at;
                        node = match restore_path(
                            &(&ordered[(level.end - 1) as usize].steps)[from as usize..at as usize],
                            &mut level.frames,
                            Some(std::mem::replace(&mut node, Value::Null)),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_21 rt::Flow::Return(Err(e)),
                        };
                    }
                    break 'defer_21 rt::Flow::Loop(rt::Jump::Continue);
                };
                drop_write_frames_iter(&mut level.frames);
                match end_21__ {
                    rt::Flow::Return(v) => break 'defer_19 v,
                    rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                    rt::Flow::Loop(rt::Jump::Continue) => continue,
                }
            }
            let steps = &ordered[first as usize].steps;
            let mut next = first + 1;
            while next < level.end
                && step_eq(
                    &steps[at as usize],
                    &ordered[next as usize].steps[at as usize],
                )
            {
                next += 1;
            }
            level.next = next;
            let is_leaf = steps.len() as u64 == at + 1;
            if is_leaf {
                level.leaves.push_grown(first);
            }
            levels.push_grown(level);
            if is_leaf {
                continue;
            }
            if next == first + 1 {
                node = match path_del(node, steps, at) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e),
                };
                continue;
            }
            let below = shared_steps(&ordered[first as usize], &ordered[(next - 1) as usize]);
            let mut frames = Vec::new();
            let end_23__: rt::Flow<_, _, std::convert::Infallible, rt::Jump> = 'defer_23: {
                rt::Flow::Value({
                    node = match take_path(
                        std::mem::replace(&mut node, Value::Null),
                        &steps[at as usize..below as usize],
                        &mut frames,
                        LeafEdit::Descend,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                    };
                    if matches!(node, Value::Null) {
                        // Nothing to delete below a null: put it back, or leave a missing key missing.
                        node = match restore_path(
                            &steps[at as usize..(below + 1) as usize],
                            &mut frames,
                            None,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_23 rt::Flow::Return(Err(e)),
                        };
                        break 'defer_23 rt::Flow::Loop(rt::Jump::Continue);
                    }
                    levels.push_grown(DeletionLevel {
                        at: below,
                        next: first,
                        end: next,
                        frames: std::mem::replace(&mut frames, Vec::new()),
                        leaves: Vec::new(),
                    });
                })
            };
            drop_write_frames_iter(&mut frames);
            match end_23__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => break 'defer_19 v,
                rt::Flow::Loop(rt::Jump::Break) => unreachable!(),
                rt::Flow::Loop(rt::Jump::Continue) => continue,
            }
        }
        Ok(node)
    };
    while !levels.is_empty() {
        let mut level = levels.pop().expect("pop of an empty buffer");
        drop_write_frames_iter(&mut level.frames);
    }
    end_19__
}

/// Deletes the keys `ordered[leaves[..]].steps[at]` from `owner`, all resolved before any goes.
pub(crate) fn remove_keys(
    mut owner: Value,
    ordered: &Vec<Path>,
    leaves: &Vec<u64>,
    at: u64,
) -> Result<Value, Fault> {
    if leaves.is_empty() {
        return Ok(owner);
    }
    for &leaf in leaves.iter() {
        if let Err(err) = check_removal(&owner, &ordered[leaf as usize].steps[at as usize]) {
            drop_value_iter(owner);
            return Err(err);
        }
    }
    let size = match &owner {
        Value::List(items) => items.len() as u64,
        Value::Object(obj) => obj.keys.len() as u64,
        _ => return Ok(owner),
    };
    let mut doomed = vec![false; size as usize];
    // Lazy difference array keeps overlapping `.Range` deletions O(M + N) instead of O(M * N).
    let mut range_delta: Vec<i64> = Vec::new();
    for &leaf in leaves.iter() {
        match &ordered[leaf as usize].steps[at as usize] {
            PathStep::Key(name) => {
                if let Value::Object(obj) = &owner
                    && let Some(i) = json_obj_find_idx(obj, name)
                {
                    doomed[i as usize] = true;
                }
            }
            PathStep::Idx { at: index, .. } => {
                if let Some(i) = resolve_index(size, *index) {
                    doomed[i as usize] = true;
                }
            }
            PathStep::Range { start, end, .. } => {
                let n = size as i64;
                let lo = resolve_slice_lo(*start, n);
                let hi = resolve_slice_hi(*end, n);
                if lo < hi {
                    if range_delta.is_empty() {
                        range_delta = vec![0; (size + 1) as usize];
                    }
                    range_delta[lo as u64 as usize] += 1;
                    range_delta[hi as u64 as usize] -= 1;
                }
            }
            PathStep::NaN | PathStep::Raw(_) => {}
        }
    }
    if !range_delta.is_empty() {
        let mut active: i64 = 0;
        for i in 0..size {
            active += range_delta[i as usize];
            if active > 0 {
                doomed[i as usize] = true;
            }
        }
    }
    match &mut owner {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let mut ks = obj.keys;
            let mut vs = obj.values;
            let mut kept = 0u64;
            for i in 0..size {
                if doomed[i as usize] {
                    continue;
                }
                if kept != i {
                    ks.swap(kept as usize, i as usize);
                }
                kept += 1;
            }
            ks.truncate(kept as usize);
            drop_marked(&mut vs, &doomed);
            Ok(object_of(ks, vs))
        }
        Value::List(items) => {
            let items = rt::deep::take(items);
            let mut vs = items;
            drop_marked(&mut vs, &doomed);
            Ok(list_of(vs))
        }
        other => {
            let other = rt::deep::take(other);
            Ok(other)
        }
    }
}

pub(crate) fn drop_marked(values: &mut Vec<Value>, doomed: &Vec<bool>) {
    let mut kept = 0u64;
    for i in 0..values.len() as u64 {
        if doomed[i as usize] {
            drop_value_iter(take_slot_null(values, i));
            continue;
        }
        if kept != i {
            values.swap(kept as usize, i as usize);
        }
        kept += 1;
    }
    values.truncate(kept as usize);
}
