//! `apps/bjq/value/access.blood`.
use crate::*;

/// Index of the last member named `key` in `keys`, or `None` when absent.
pub(crate) fn object_find_idx(keys: &Vec<Str>, key: &str) -> Option<u64> {
    object_find_before(keys, key, keys.len() as u64)
}

pub(crate) fn object_find_before(keys: &Vec<Str>, key: &str, limit: u64) -> Option<u64> {
    let mut i: u64 = limit;
    while i > 0 {
        i = i - 1;
        if keys[i as usize] == *key {
            return Some(i);
        }
    }
    None
}

/// The last value `key` names in an object, distinguishing an explicit `null` from a missing key.
pub(crate) fn object_find(v: &Value, key: &str) -> Option<Value> {
    match v {
        Value::Object(obj) => match json_obj_find_idx(obj, key) {
            Some(i) => Some(clone_value(&obj.values[i as usize])),
            None => None,
        },
        _ => None,
    }
}

/// The last value `key` names in an object, or null: jq keeps one member per key and the last
/// one written wins.
pub(crate) fn object_get(v: &Value, key: &str) -> Value {
    match object_find(v, key) {
        Some(value) => value,
        None => Value::Null,
    }
}

/// jq 1.8.2 formats value previews in errors into a 30-byte C buffer (29 bytes plus NUL).
pub(crate) const PREVIEW_LIMIT: u64 = 29;

/// Formats `type (preview)` using [[PREVIEW_LIMIT]]; also the value a `catch` receives.
pub(crate) fn describe(v: &Value) -> Str {
    rt::text(&[&type_name(v), &" (", &preview_json(v), &")"])
}

/// Leave room for an ellipsis and the closing delimiter within [[PREVIEW_LIMIT]] bytes without
/// splitting the last UTF-8 code point.
pub(crate) fn clip_preview(text: Str, close: &str) -> Str {
    if (text.len() as u64) <= PREVIEW_LIMIT {
        return text;
    }
    let mut n = PREVIEW_LIMIT - 3 - close.len() as u64;
    while n > 0 && (text.as_bytes()[n as usize] & 192) == 128 {
        n -= 1;
    }
    rt::text(&[&&text[..n as usize], &"...", &close])
}

pub(crate) fn push_json_str_bounded(out: &mut Bytes, value: &str) {
    let mut n = (value.len() as u64).min(PREVIEW_LIMIT + 1);
    while n < value.len() as u64 && (value.as_bytes()[n as usize] & 192) == 128 {
        n += 1;
    }
    push_json_str(out, &value[..n as usize]);
}

/// Compact JSON prefix writer stopping once `out` exceeds [[PREVIEW_LIMIT]] bytes, matching
/// `to_json_text` byte-for-byte in `O(PREVIEW_LIMIT)` stack and time (except `.Number`, which
/// scans `value.text` via `needs_dec_reformat` and `push_number_text`).
pub(crate) fn render_preview(v: &Value, out: &mut Bytes) {
    if out.len() as u64 > PREVIEW_LIMIT {
        return;
    }
    match v {
        Value::Null => rt::push_bytes(out, "null".as_bytes()),
        Value::Bool(value) => {
            rt::push_bytes(out, (if *value { "true" } else { "false" }).as_bytes())
        }
        Value::Number(value) => {
            let t = &value.text;
            if t.len() as u64 > PREVIEW_LIMIT + 1
                && t.as_bytes()[0] != b'+'
                && t != "NaN"
                && !needs_dec_reformat(t.as_bytes(), 0, t.len() as u64)
            {
                rt::push_bytes(out, (&t[..(PREVIEW_LIMIT + 1) as usize]).as_bytes());
            } else {
                push_number_text(out, t);
            }
        }
        Value::Str(value) => push_json_str_bounded(out, value),
        Value::List(items) => {
            if items.is_empty() {
                rt::push_bytes(out, "[]".as_bytes());
                return;
            }
            rt::push_byte(out, b'[');
            for i in 0..items.len() as u64 {
                if out.len() as u64 > PREVIEW_LIMIT {
                    return;
                }
                if i > 0 {
                    rt::push_byte(out, b',');
                }
                render_preview(&items[i as usize], out);
            }
            rt::push_byte(out, b']');
        }
        Value::Object(JsonObj { keys, values, .. }) => {
            if keys.is_empty() {
                rt::push_bytes(out, "{}".as_bytes());
                return;
            }
            rt::push_byte(out, b'{');
            for i in 0..keys.len() as u64 {
                if out.len() as u64 > PREVIEW_LIMIT {
                    return;
                }
                if i > 0 {
                    rt::push_byte(out, b',');
                }
                push_json_str_bounded(out, &keys[i as usize]);
                rt::push_byte(out, b':');
                render_preview(&values[i as usize], out);
            }
            rt::push_byte(out, b'}');
        }
    }
}

pub(crate) fn preview_string(value: &str) -> Str {
    let mut out = Bytes::with_capacity(64);
    push_json_str_bounded(&mut out, value);
    clip_preview(bytes_to_str(&out).unwrap_or_default(), "\"")
}

pub(crate) fn preview_json(v: &Value) -> Str {
    if let Value::Str(value) = v {
        return preview_string(value);
    }
    let close: &str = if matches!(v, Value::List(_)) {
        "]"
    } else if matches!(v, Value::Object(_)) {
        "}"
    } else {
        ""
    };
    let mut out = Bytes::with_capacity(64);
    render_preview(v, &mut out);
    clip_preview(bytes_to_str(&out).unwrap_or_default(), close)
}

pub(crate) fn arithmetic_fault(a: &Value, b: &Value, how: &str) -> Fault {
    runtime(&rt::text(&[
        &describe(a),
        &" and ",
        &describe(b),
        &" cannot be ",
        &how,
    ]))
}

pub(crate) fn bad_index_type_fault(owner_kind: &str, key: &Value) -> Fault {
    runtime(&rt::text(&[
        &"Cannot index ",
        &owner_kind,
        &" with ",
        &describe(key),
    ]))
}

pub(crate) fn bad_index_fault(owner: &Value, key: &Value) -> Fault {
    bad_index_type_fault(&type_name(owner), key)
}

pub(crate) fn fail_field_type(kind: &str, name: &str) -> Result<(), Fault> {
    let key = preview_string(name);
    Err(runtime(&rt::text(&[
        &"Cannot index ",
        &kind,
        &" with string (",
        &key,
        &")",
    ])))
}

pub(crate) fn fail_field(input: &Value, name: &str) -> Result<(), Fault> {
    if matches!(input, Value::Object(_) | Value::Null) {
        return Ok(());
    }
    fail_field_type(&type_name(input), name)
}

pub(crate) fn fail_index_i64_type(kind: &str, index: i64) -> Result<(), Fault> {
    Err(runtime(&rt::text(&[
        &"Cannot index ",
        &kind,
        &" with number (",
        &i64_text(index),
        &")",
    ])))
}

pub(crate) fn fail_index_i64(input: &Value, index: i64) -> Result<(), Fault> {
    if !matches!(input, Value::List(_) | Value::Null) {
        fail_index_i64_type(&type_name(input), index)?;
    };
    Ok(())
}

pub(crate) fn fail_index_num_text(input: &Value, text: &str) -> Result<(), Fault> {
    if !matches!(input, Value::List(_) | Value::Null) {
        return Err(bad_index_fault(
            input,
            &Value::Number(Number {
                text: rt::owned(&text),
            }),
        ));
    };
    Ok(())
}

pub(crate) fn fail_index_nan(input: &Value) -> Result<(), Fault> {
    if !matches!(input, Value::List(_) | Value::Null) {
        return Err(runtime(&rt::text(&[
            &"Cannot index ",
            &type_name(input),
            &" with number (null)",
        ])));
    };
    Ok(())
}

pub(crate) fn fail_index_step(input: &Value, step: &PathStep) -> Result<(), Fault> {
    if matches!(input, Value::List(_) | Value::Null) {
        return Ok(());
    }
    match step {
        PathStep::Idx { at, spelling: None } => fail_index_i64_type(&type_name(input), *at),
        PathStep::Idx {
            spelling: Some(text),
            ..
        } => fail_index_num_text(input, text),
        PathStep::NaN => fail_index_nan(input),
        _ => Err(bad_index_fault(input, &path_step_value(step))),
    }
}

pub(crate) fn slice_step_object(start: Option<SliceBound>, end: Option<SliceBound>) -> Value {
    let mut obj = ObjAccum::new();
    obj.set("start", path_bound(start));
    obj.set("end", path_bound(end));
    obj.into_value()
}

pub(crate) fn fail_slice_raw(
    input: &Value,
    from: Option<SliceBound>,
    to: Option<SliceBound>,
    raw: &Option<Value>,
) -> Result<(), Fault> {
    if matches!(input, Value::List(_) | Value::Str(_) | Value::Null) {
        return Ok(());
    }
    let key = match raw {
        Some(obj) => clone_value(obj),
        None => slice_step_object(from, to),
    };
    let err = bad_index_fault(input, &key);
    drop_value_iter(key);
    Err(err)
}

pub(crate) fn fail_iterate(input: &Value) -> Result<(), Fault> {
    if !matches!(input, Value::List(_) | Value::Object(_)) {
        return Err(runtime(&rt::text(&[
            &"Cannot iterate over ",
            &describe(input),
        ])));
    };
    Ok(())
}

pub(crate) fn resolve_index(len: u64, index: i64) -> Option<u64> {
    let n: i64 = len as i64;
    if index < 0 && index < 0 - n {
        return None;
    }
    let at: i64 = if index < 0 { index + n } else { index };
    if at < 0 || at >= n {
        None
    } else {
        Some(at as u64)
    }
}

/// `input.key`: null when the key is missing, an error when the input is not an object, and
/// `.None` when the step was written `?`.
#[inline]
pub(crate) fn field_one(input: &Value, name: &str, optional: bool) -> Result<Option<Value>, Fault> {
    match input {
        Value::Object(obj) => match json_obj_find_idx(obj, name) {
            Some(i) => Ok(Some(clone_value(&obj.values[i as usize]))),
            None => Ok(Some(Value::Null)),
        },
        Value::Null => Ok(Some(Value::Null)),
        _ => {
            if !optional {
                fail_field(input, name)?;
            }
            Ok(None)
        }
    }
}

pub(crate) fn field_into(
    input: &Value,
    name: &str,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if let Some(v) = field_one(input, name, optional)? {
        out.push_grown(v);
    };
    Ok(())
}

/// `input[i]`: negative counts from the end, an index outside the array is null.
#[inline]
pub(crate) fn index_one(input: &Value, index: i64, optional: bool) -> Result<Option<Value>, Fault> {
    match input {
        Value::List(items) => match resolve_index(items.len() as u64, index) {
            Some(at) => Ok(Some(clone_value(&items[at as usize]))),
            None => Ok(Some(Value::Null)),
        },
        Value::Null => Ok(Some(Value::Null)),
        _ => {
            if !optional {
                fail_index_i64(input, index)?;
            }
            Ok(None)
        }
    }
}

pub(crate) fn index_into(
    input: &Value,
    index: i64,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if let Some(v) = index_one(input, index, optional)? {
        out.push_grown(v);
    };
    Ok(())
}

/// Owned `input.key`: extracts the selected value in O(1) without cloning its subtree and drops
/// any remaining siblings iteratively so deep `.a.a.a...` chains stay O(depth).
pub(crate) fn field_owned_into(
    mut input: Value,
    name: &str,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut input {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let ks = obj.keys;
            let mut vs = obj.values;
            let idx = obj.index;
            match obj_parts_find_idx(&ks, &idx, name) {
                Some(i) => {
                    out.push_grown(take_slot(&mut vs, i));
                    drop_value_iter(list_of(vs));
                    Ok(())
                }
                None => {
                    drop_value_iter(list_of(vs));
                    out.push_grown(Value::Null);
                    Ok(())
                }
            }
        }
        Value::Null => {
            out.push_grown(Value::Null);
            Ok(())
        }
        Value::List(items) => {
            let items = rt::deep::take(items);
            drop_value_iter(list_of(items));
            if !optional {
                fail_field_type("array", name)?;
            };
            Ok(())
        }
        Value::Bool(..) => {
            if !optional {
                fail_field_type("boolean", name)?;
            };
            Ok(())
        }
        Value::Number(..) => {
            if !optional {
                fail_field_type("number", name)?;
            };
            Ok(())
        }
        Value::Str(..) => {
            if !optional {
                fail_field_type("string", name)?;
            };
            Ok(())
        }
    }
}

/// Owned `input[i]`: extracts the selected element in O(1) without cloning its subtree.
pub(crate) fn index_owned_into(
    mut input: Value,
    index: i64,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            let mut b = items;
            match resolve_index(b.len() as u64, index) {
                Some(at) => {
                    out.push_grown(take_slot(&mut b, at));
                    drop_value_iter(list_of(b));
                    Ok(())
                }
                None => {
                    drop_value_iter(list_of(b));
                    out.push_grown(Value::Null);
                    Ok(())
                }
            }
        }
        Value::Null => {
            out.push_grown(Value::Null);
            Ok(())
        }
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let ks = obj.keys;
            let vs = obj.values;
            drop_object_buffers(ks, vs);
            if !optional {
                fail_index_i64_type("object", index)?;
            };
            Ok(())
        }
        Value::Bool(..) => {
            if !optional {
                fail_index_i64_type("boolean", index)?;
            };
            Ok(())
        }
        Value::Number(..) => {
            if !optional {
                fail_index_i64_type("number", index)?;
            };
            Ok(())
        }
        Value::Str(..) => {
            if !optional {
                fail_index_i64_type("string", index)?;
            };
            Ok(())
        }
    }
}

/// Dynamic `input[key]`: string indexes object/null, number indexes array/null (`NaN` -> `null`),
/// and container/boolean/null keys follow jq 1.8.2's `jv_get` slice/subarray/fault contract.
pub(crate) fn dyn_index_one(
    input: &Value,
    key: &Value,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    match key {
        Value::Str(value) => field_one(input, value, optional),
        Value::Number(value) => {
            if matches!(input, Value::List(_) | Value::Null)
                && let Some(idx) = exact_int_key(&value.text)
            {
                return index_one(input, idx, optional);
            }
            if is_nan_text(&value.text) {
                return Ok(match input {
                    Value::List(_) | Value::Null => Some(Value::Null),
                    _ => {
                        if !optional {
                            fail_index_nan(input)?;
                        }
                        None
                    }
                });
            }
            if matches!(input, Value::List(_) | Value::Null) {
                index_one(input, index_int_of(&value.text), optional)
            } else {
                if !optional {
                    fail_index_num_text(input, &value.text)?;
                }
                Ok(None)
            }
        }
        other => read_child_borrowed(input, &dynamic_step(other), optional),
    }
}

pub(crate) fn dyn_index_into(
    input: &Value,
    key: &Value,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if let Some(v) = dyn_index_one(input, key, optional)? {
        out.push_grown(v);
    };
    Ok(())
}

pub(crate) fn clamp_bound(bound: i64, n: i64) -> i64 {
    // `i64.MIN + n` would overflow; a bound that far below zero clamps to 0.
    let b: i64 = if bound >= 0 {
        bound
    } else if bound < 0 - n {
        return 0;
    } else {
        bound + n
    };
    if b > n { n } else { b }
}

pub(crate) fn resolve_slice_lo(bound: Option<SliceBound>, n: i64) -> i64 {
    match bound {
        None => 0,
        Some(SliceBound::Int(v)) => clamp_bound(v, n),
        Some(SliceBound::Float(raw)) => {
            if raw.is_nan() {
                return 0;
            }
            let nf: f64 = n as f64;
            let s: f64 = if raw < 0.0 { raw + nf } else { raw };
            if s <= 0.0 {
                0
            } else if s >= nf {
                n
            } else {
                s.floor() as i64
            }
        }
    }
}

pub(crate) fn resolve_slice_hi(bound: Option<SliceBound>, n: i64) -> i64 {
    match bound {
        None => n,
        Some(SliceBound::Int(v)) => clamp_bound(v, n),
        Some(SliceBound::Float(raw)) => {
            if raw.is_nan() {
                return n;
            }
            let nf: f64 = n as f64;
            let e: f64 = if raw < 0.0 { raw + nf } else { raw };
            if e <= 0.0 {
                0
            } else if e >= nf {
                n
            } else {
                e.ceil() as i64
            }
        }
    }
}

#[inline]
pub(crate) fn slice_bound_of_text(text: &str) -> SliceBound {
    if let Some(n) = exact_int_key(text) {
        return SliceBound::Int(n);
    }
    if is_plain_int(text) {
        return SliceBound::Int(int_of(text));
    }
    SliceBound::Float(text_f64(text))
}

/// `input[from:to]` on an array or a string, its bounds clamped to the length (with jq 1.8's
/// `floor(start)` / `ceil(end)` rounding for floats), negative counting from the end.
pub(crate) fn slice_one_raw(
    input: &Value,
    from: Option<SliceBound>,
    to: Option<SliceBound>,
    raw: &Option<Value>,
    optional: bool,
) -> Result<Option<Value>, Fault> {
    match input {
        Value::List(items) => {
            let n: i64 = items.len() as u64 as i64;
            let lo: i64 = resolve_slice_lo(from, n);
            let hi: i64 = resolve_slice_hi(to, n);
            let mut sliced = Vec::new();
            if lo < hi {
                buf_reserve(&mut sliced, (hi - lo) as u64);
                for i in lo..hi {
                    sliced.push_grown(clone_value(&items[i as u64 as usize]));
                }
            }
            Ok(Some(Value::List(sliced)))
        }
        Value::Str(value) => {
            let from_nonneg: Option<u64> = match from {
                None => Some(0),
                Some(SliceBound::Int(f)) if f >= 0 => Some(f as u64),
                _ => None,
            };
            if let Some(lo_u) = from_nonneg {
                match to {
                    None => {
                        let a = char_byte_from(value, 0, lo_u);
                        return Ok(Some(Value::Str(Str::from(&value[a as usize..value.len()]))));
                    }
                    Some(SliceBound::Int(t)) if t >= 0 => {
                        let hi_u = t as u64;
                        if lo_u >= hi_u {
                            return Ok(Some(Value::Str(Str::new())));
                        }
                        let a = char_byte_from(value, 0, lo_u);
                        let b = char_byte_from(value, a, hi_u - lo_u);
                        return Ok(Some(Value::Str(Str::from(&value[a as usize..b as usize]))));
                    }
                    _ => {}
                }
            }
            let n_u = rt::text::char_count(value);
            let n = n_u as i64;
            let lo = resolve_slice_lo(from, n);
            let hi = resolve_slice_hi(to, n);
            if lo >= hi {
                return Ok(Some(Value::Str(Str::new())));
            }
            let lo_u = lo as u64;
            let hi_u = hi as u64;
            if n_u == value.len() as u64 {
                return Ok(Some(Value::Str(Str::from(
                    &value[lo_u as usize..hi_u as usize],
                ))));
            }
            let a = char_byte_from(value, 0, lo_u);
            let b = char_byte_from(value, a, hi_u - lo_u);
            Ok(Some(Value::Str(Str::from(&value[a as usize..b as usize]))))
        }
        Value::Null => Ok(Some(Value::Null)),
        _ => {
            if !optional {
                fail_slice_raw(input, from, to, raw)?;
            }
            Ok(None)
        }
    }
}

pub(crate) fn slice_into_raw(
    input: &Value,
    from: Option<SliceBound>,
    to: Option<SliceBound>,
    raw: &Option<Value>,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if let Some(v) = slice_one_raw(input, from, to, raw, optional)? {
        out.push_grown(v);
    };
    Ok(())
}

pub(crate) fn slice_into(
    input: &Value,
    from: Option<SliceBound>,
    to: Option<SliceBound>,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    slice_into_raw(input, from, to, &None, optional, out)
}

/// Byte offset `delta` codepoints after byte offset `start_byte` (capped at `s.len()`).
pub(crate) fn char_byte_from(s: &str, start_byte: u64, delta: u64) -> u64 {
    let bytes = s.as_bytes();
    if start_byte >= bytes.len() as u64 || delta == 0 {
        return if start_byte > bytes.len() as u64 {
            bytes.len() as u64
        } else {
            start_byte
        };
    }
    let rem = bytes.len() as u64 - start_byte;
    let span = if delta < rem { delta } else { rem };
    let end = start_byte + span;
    if rt::bytes::is_ascii(&bytes[start_byte as usize..end as usize]) {
        return end;
    }
    let mut i: u64 = start_byte;
    let mut c: u64 = 0;
    while i < bytes.len() as u64 && c < delta {
        i += rt::text::scalar_len(bytes[i as usize]);
        c += 1;
    }
    if i > bytes.len() as u64 {
        bytes.len() as u64
    } else {
        i
    }
}

/// `.[]`: the elements of an array or the values of an object, in written order.
pub(crate) fn iterate_into(
    input: &Value,
    optional: bool,
    want: u64,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            buf_reserve(out, items.len() as u64);
            for i in 0..items.len() as u64 {
                if want > 0 && out.len() as u64 >= want {
                    return Ok(());
                }
                out.push_grown(clone_value(&items[i as usize]));
            }
            Ok(())
        }
        Value::Object(JsonObj {
            keys: _, values, ..
        }) => {
            buf_reserve(out, values.len() as u64);
            for i in 0..values.len() as u64 {
                if want > 0 && out.len() as u64 >= want {
                    return Ok(());
                }
                out.push_grown(clone_value(&values[i as usize]));
            }
            Ok(())
        }
        _ => {
            if !optional {
                fail_iterate(input)?;
            };
            Ok(())
        }
    }
}

/// `.[]` taking ownership of `input`, moving every element directly into `out` with zero clones.
pub(crate) fn iterate_owned_into(
    mut input: Value,
    optional: bool,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if !optional {
        fail_iterate(&input)?;
    }
    match &mut input {
        Value::List(items) => {
            let items = rt::deep::take(items);
            {
                move_buf_into(items, out);
                Ok(())
            }
        }
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            let vs = obj.values;
            move_buf_into(vs, out);
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) fn is_cmp_op(op: BinOp) -> bool {
    matches!(op, BinOp::Eq)
        || matches!(op, BinOp::Ne)
        || matches!(op, BinOp::Lt)
        || matches!(op, BinOp::Le)
        || matches!(op, BinOp::Gt)
        || matches!(op, BinOp::Ge)
}

pub(crate) fn eval_cmp_op(op: BinOp, a: &Value, b: &Value) -> bool {
    if matches!(op, BinOp::Eq) {
        return value_eq(a, b);
    }
    if matches!(op, BinOp::Ne) {
        return !value_eq(a, b);
    }
    let order = value_cmp_at(a, b, 0, OrderRule::Relation);
    if matches!(op, BinOp::Lt) {
        return matches!(order, Ordering::Less);
    }
    if matches!(op, BinOp::Le) {
        return !matches!(order, Ordering::Greater);
    }
    if matches!(op, BinOp::Gt) {
        return matches!(order, Ordering::Greater);
    }
    !matches!(order, Ordering::Less)
}

pub(crate) fn binary(op: BinOp, a: &Value, b: &Value) -> Result<Value, Fault> {
    if is_cmp_op(op) {
        return Ok(Value::Bool(eval_cmp_op(op, a, b)));
    }
    if matches!(op, BinOp::Add) {
        return value_add(a, b);
    }
    if matches!(op, BinOp::Sub) {
        return value_sub(a, b);
    }
    if matches!(op, BinOp::Mul) {
        return value_mul(a, b);
    }
    if matches!(op, BinOp::Div) {
        return value_div(a, b);
    }
    value_mod(a, b)
}
