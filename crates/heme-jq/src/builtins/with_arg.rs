//! `apps/bjq/builtins/with_arg.blood`.
use crate::*;

// ---------------------------------------------------------------- with an argument
#[inline]
pub(crate) fn push_clone(out: &mut Vec<Value>, v: &Value) {
    out.push_grown(clone_value(v));
}

pub(crate) fn select_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let hits: u64 = eval_truthy_count(ast, arg, input)?;
    for _ in 0..hits {
        push_clone(out, input);
    }
    Ok(())
}

pub(crate) fn select_by_owned_into(
    ast: &mut Ast,
    arg: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let hits: u64 = eval_truthy_count(ast, arg, &input)?;
    if hits == 0 {
        return Ok(());
    }
    for _ in 1..hits {
        push_clone(out, &input);
    }
    out.push_grown(input);
    Ok(())
}

/// `map(f)` on borrowed `input`: reads each element by borrow and pushes outputs directly into the
/// result buffer with zero intermediate buffers or parent clones.
pub(crate) fn map_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut mapped: Vec<Value> = Vec::new();
    match input {
        Value::List(items) => {
            buf_reserve(&mut mapped, items.len() as u64);
            for i in 0..items.len() as u64 {
                eval_into(ast, arg, &items[i as usize], &mut mapped)?;
            }
            out.push_grown(guard_container_depth(ast, Value::List(mapped), 1)?);
            Ok(())
        }
        Value::Object(JsonObj { values, .. }) => {
            buf_reserve(&mut mapped, values.len() as u64);
            for i in 0..values.len() as u64 {
                eval_into(ast, arg, &values[i as usize], &mut mapped)?;
            }
            out.push_grown(guard_container_depth(ast, Value::List(mapped), 1)?);
            Ok(())
        }
        _ => fail_iterate(input),
    }
}

/// `map(f)` taking ownership of `input`: moves each element into `f` so filters like
/// `map(select(p))` transfer matching elements without cloning them.
pub(crate) fn map_by_owned_into(
    ast: &mut Ast,
    arg: NodeId,
    input: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if matches!(input, Value::List(_)) {
        map_list_owned(ast, arg, input, out)?;
        return Ok(());
    }
    if !matches!(input, Value::Object(_)) {
        fail_iterate(&input)?;
    }
    map_object_owned(ast, arg, input, out)
}

/// The array arm of `map_by_owned_into`, alone in its own match so the element buffer is moved
/// out of the payload rather than borrowed from it.
pub(crate) fn map_list_owned(
    ast: &mut Ast,
    arg: NodeId,
    mut v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut v {
        Value::List(items) => {
            let items = rt::deep::take(items);
            let src: Vec<Value> = items;
            map_each_owned(ast, arg, src, out)
        }
        _ => Ok(()),
    }
}

/// The object arm of `map_by_owned_into`: an object's `.[]` is its member values, in order.
pub(crate) fn map_object_owned(
    ast: &mut Ast,
    arg: NodeId,
    mut v: Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match &mut v {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            map_values_each_owned(ast, arg, ObjAccum::from_json_obj(obj), out)
        }
        _ => Ok(()),
    }
}

/// `map(f)` over an object's member values, popped off the accumulator in member order.
pub(crate) fn map_values_each_owned(
    ast: &mut Ast,
    arg: NodeId,
    mut acc: ObjAccum,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut mapped: Vec<Value> = Vec::new();
    buf_reserve(&mut mapped, acc.values.len() as u64);
    reverse_buf(&mut acc.values);
    while !acc.values.is_empty() {
        eval_owned_into(
            ast,
            arg,
            acc.values.pop().expect("pop of an empty buffer"),
            &mut mapped,
        )?;
    }
    out.push_grown(guard_container_depth(ast, Value::List(mapped), 1)?);
    Ok(())
}

/// `map(f)` over one owned buffer of elements, handed in through a `move` parameter: a match
/// payload is a view, and popping a viewed buffer copies the prefix instead of moving it.
pub(crate) fn map_each_owned(
    ast: &mut Ast,
    arg: NodeId,
    src: Vec<Value>,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let mut items: Vec<Value> = src;
    let mut mapped: Vec<Value> = Vec::new();
    buf_reserve(&mut mapped, items.len() as u64);
    reverse_buf(&mut items);
    while !items.is_empty() {
        eval_owned_into(
            ast,
            arg,
            items.pop().expect("pop of an empty buffer"),
            &mut mapped,
        )?;
    }
    out.push_grown(guard_container_depth(ast, Value::List(mapped), 1)?);
    Ok(())
}

/// `map_values(f)`: jq's `.[] |= f`, so `f` stops at its first output and an element without
/// one is removed.
pub(crate) fn map_values_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match input {
        Value::List(items) => {
            let mut ov: Vec<Value> = Vec::new();
            buf_reserve(&mut ov, items.len() as u64);
            for i in 0..items.len() as u64 {
                first_by_into(ast, arg, &items[i as usize], &mut ov)?;
            }
            out.push_grown(guard_container_depth(ast, Value::List(ov), 1)?);
            Ok(())
        }
        Value::Object(JsonObj { keys, values, .. }) => {
            let mut ok: Vec<Str> = Vec::new();
            let mut ov: Vec<Value> = Vec::new();
            buf_reserve(&mut ok, keys.len() as u64);
            buf_reserve(&mut ov, keys.len() as u64);
            for i in 0..keys.len() as u64 {
                first_by_into(ast, arg, &values[i as usize], &mut ov)?;
                if ov.len() > ok.len() {
                    ok.push_grown(keys[i as usize].clone());
                }
            }
            out.push_grown(guard_container_depth(ast, object_of(ok, ov), 1)?);
            Ok(())
        }
        other => fail_iterate(other),
    }
}

pub(crate) fn has_single(container: &Value, key: &Value) -> Result<bool, Fault> {
    if matches!(container, Value::Null) {
        return Ok(false);
    }
    if let Value::Object(obj) = container
        && let Value::Str(name) = key
    {
        return Ok(matches!(json_obj_find_idx(obj, name), Some(_)));
    }
    if let Value::List(items) = container
        && matches!(key, Value::Number(_))
    {
        let f = as_f64(key);
        return Ok(f > -1.0 && f < items.len() as u64 as f64 && !items.is_empty());
    }
    Err(runtime(&rt::text(&[
        &"Cannot check whether ",
        &type_name(container),
        &" has a ",
        &type_name(key),
        &" key",
    ])))
}

pub(crate) fn contains_single(hay: &Value, needle: &Value) -> Result<bool, Fault> {
    if kind_rank(hay) != kind_rank(needle) {
        return Err(runtime(&rt::text(&[
            &describe(hay),
            &" and ",
            &describe(needle),
            &" cannot have their containment checked",
        ])));
    }
    contains_value_at(hay, needle, 0, 0)
}

pub(crate) fn contains_list_rhs(
    hi: Vec<Value>,
    mut n: Value,
    call_depth: u64,
    hays: &mut Vec<Value>,
    needles: &mut Vec<Value>,
) -> Result<bool, Fault> {
    let mut lh = hi;
    match &mut n {
        Value::List(ni) => {
            let ni = rt::deep::take(ni);
            let mut ln = ni;
            if ln.is_empty() {
                drop_value_iter(list_of(lh));
                return Ok(true);
            }
            if lh.is_empty() {
                drop_value_iter(list_of(ln));
                return Ok(false);
            }
            if lh.len() == 1 && ln.len() == 1 {
                hays.push_grown(lh.pop().expect("pop of an empty buffer"));
                needles.push_grown(ln.pop().expect("pop of an empty buffer"));
                return Ok(true);
            }
            if call_depth >= 256 {
                drop_value_iter(list_of(lh));
                drop_value_iter(list_of(ln));
                return Err(runtime("Path too deep"));
            }
            let matched_all = 'find_9: {
                for i in 0..ln.len() as u64 {
                    let hit = 'find_11: {
                        for k in 0..lh.len() as u64 {
                            if contains_value_at(
                                &lh[k as usize],
                                &ln[i as usize],
                                0,
                                call_depth + 1,
                            )? {
                                break 'find_11 true;
                            }
                        }
                        false
                    };
                    if !hit {
                        break 'find_9 false;
                    }
                }
                true
            };
            drop_value_iter(list_of(lh));
            drop_value_iter(list_of(ln));
            Ok(matched_all)
        }
        Value::Object(nobj) => {
            let nobj = rt::deep::take(nobj);
            let nk = nobj.keys;
            let nv = nobj.values;
            drop_value_iter(list_of(lh));
            drop_value_iter(object_of(nk, nv));
            Ok(false)
        }
        _ => {
            drop_value_iter(list_of(lh));
            Ok(false)
        }
    }
}

pub(crate) fn contains_obj_rhs(
    hk: Vec<Str>,
    hv: Vec<Value>,
    mut n: Value,
    hays: &mut Vec<Value>,
    needles: &mut Vec<Value>,
) -> bool {
    let kh = hk;
    let mut vh = hv;
    match &mut n {
        Value::Object(nobj) => {
            let nobj = rt::deep::take(nobj);
            let kn = nobj.keys;
            let mut vn = nobj.values;
            let hm = key_last_map(&kh);
            let nm = key_last_map(&kn);
            let mut ok_obj = true;
            for i in 0..kn.len() as u64 {
                let k = &kn[i as usize];
                if let Some(last_i) = nm.lookup_str(k)
                    && last_i == i
                {
                    match hm.lookup_str(k) {
                        None => {
                            ok_obj = false;
                            break;
                        }
                        Some(hi_idx) => {
                            hays.push_grown(take_slot_null(&mut vh, hi_idx));
                            needles.push_grown(take_slot_null(&mut vn, i));
                        }
                    }
                }
            }
            drop_value_iter(list_of(vh));
            drop_value_iter(list_of(vn));
            ok_obj
        }
        Value::List(ni) => {
            let ni = rt::deep::take(ni);
            drop_value_iter(object_of(kh, vh));
            drop_value_iter(list_of(ni));
            false
        }
        _ => {
            drop_value_iter(object_of(kh, vh));
            false
        }
    }
}

pub(crate) fn drop_scalar_rhs(mut n: Value) {
    match &mut n {
        Value::List(items) => {
            let items = rt::deep::take(items);
            drop_value_iter(list_of(items))
        }
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            drop_value_iter(Value::Object(obj))
        }
        _ => {}
    }
}

pub(crate) fn contains_deep(hay: Value, needle: Value, call_depth: u64) -> Result<bool, Fault> {
    let mut hays = vec![hay];
    let mut needles = vec![needle];
    while !hays.is_empty() {
        let mut h = hays.pop().expect("pop of an empty buffer");
        let mut n = needles.pop().expect("pop of an empty buffer");
        let res: Result<bool, Fault> = match 'try_15: {
            let ok: bool = match &mut h {
                Value::Null => {
                    if matches!(n, Value::Null) {
                        true
                    } else {
                        drop_scalar_rhs(n);
                        false
                    }
                }
                Value::Bool(hv) => {
                    let hv = *hv;
                    match n {
                        Value::Bool(nv) => hv == nv,
                        other => {
                            drop_scalar_rhs(other);
                            false
                        }
                    }
                }
                Value::Number(hv) => {
                    let hv = rt::deep::take(hv);
                    match &mut n {
                        Value::Number(nv) => {
                            let nv = rt::deep::take(nv);
                            number_eq(&hv.text, &nv.text)
                        }
                        other => {
                            let other = rt::deep::take(other);
                            drop_scalar_rhs(other);
                            false
                        }
                    }
                }
                Value::Str(hs) => {
                    let hs = rt::deep::take(hs);
                    match &mut n {
                        Value::Str(ns) => {
                            let ns = rt::deep::take(ns);
                            hs.contains(&*ns)
                        }
                        other => {
                            let other = rt::deep::take(other);
                            drop_scalar_rhs(other);
                            false
                        }
                    }
                }
                Value::List(hi) => {
                    let hi = rt::deep::take(hi);
                    match contains_list_rhs(hi, n, call_depth, &mut hays, &mut needles) {
                        Ok(v) => v,
                        Err(e) => break 'try_15 Err(e),
                    }
                }
                Value::Object(hobj) => {
                    let hobj = rt::deep::take(hobj);
                    let hk = hobj.keys;
                    let hv = hobj.values;
                    contains_obj_rhs(hk, hv, n, &mut hays, &mut needles)
                }
            };
            Ok(Ok(ok))
        } {
            Ok(v) => v,
            Err(err) => Err(err.clone()),
        };
        match &res {
            Ok(ok) => {
                if !*ok {
                    drop_value_iter(list_of(hays));
                    drop_value_iter(list_of(needles));
                    return Ok(false);
                }
            }
            Err(err) => {
                drop_value_iter(list_of(hays));
                drop_value_iter(list_of(needles));
                return Err(err.clone());
            }
        }
    }
    Ok(true)
}

pub(crate) fn obj_contains_indexed(
    hk: &Vec<Str>,
    hv: &Vec<Value>,
    hi: &Vec<u32>,
    nk: &Vec<Str>,
    nv: &Vec<Value>,
    ni: &Vec<u32>,
    depth: u64,
    call_depth: u64,
) -> Result<bool, Fault> {
    let nn: u64 = nk.len() as u64;
    let n_unique: bool = obj_index_valid(nk, ni) && obj_index_nonzero(ni) == nn;
    for i in 0..nn {
        let k = &nk[i as usize];
        if !n_unique {
            if !matches!(obj_parts_find_idx(nk, ni, k), Some(last_i) if last_i == i) {
                continue;
            }
        }
        match obj_parts_find_idx(hk, hi, k) {
            None => return Ok(false),
            Some(hi_idx) => {
                if !contains_value_at(&hv[hi_idx as usize], &nv[i as usize], depth + 1, call_depth)?
                {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

/// `contains`: a string holds a substring, an array holds an element that contains each of the
/// needle's, an object holds each of the needle's keys with a containing value (zero value clones;
/// reuses prebuilt `JsonObj.index` or scratch `buf<u32>` indices for wide objects). Nested type
/// mismatches return `false` matching jq 1.7.
pub(crate) fn contains_value_at(
    hay: &Value,
    needle: &Value,
    depth: u64,
    call_depth: u64,
) -> Result<bool, Fault> {
    if depth >= FAST_WALK_DEPTH {
        return contains_deep(clone_value(hay), clone_value(needle), call_depth);
    }
    match hay {
        Value::Str(hs) => match needle {
            Value::Str(ns) => Ok(hs.contains(&**ns)),
            _ => Ok(false),
        },
        Value::List(hi) => match needle {
            Value::List(ni) => {
                if hi.len() as u64 >= OBJ_MAP_THRESHOLD && ni.len() as u64 >= OBJ_MAP_THRESHOLD {
                    // For null, bool, and exact ints in ±2^53, `contains` equals `value_eq`
                    // (strings use substring containment and must stay on the recursive loop).
                    let all_needle_eq: bool = 'find_17: {
                        for i in 0..ni.len() as u64 {
                            match ni[i as usize] {
                                Value::Null | Value::Bool(..) | Value::Number(..) => {}
                                Value::Str(..) | Value::List(..) | Value::Object(_) => {
                                    break 'find_17 false;
                                }
                            }
                        }
                        true
                    };
                    if all_needle_eq {
                        let mut has_null: bool = false;
                        let mut has_false: bool = false;
                        let mut has_true: bool = false;
                        let mut int_count: u64 = 0;
                        let hay_exact_nums: bool = 'find_19: {
                            for k in 0..hi.len() as u64 {
                                match &hi[k as usize] {
                                    Value::Null => {
                                        has_null = true;
                                    }
                                    Value::Bool(bv) => {
                                        if *bv {
                                            has_true = true;
                                        } else {
                                            has_false = true;
                                        }
                                    }
                                    Value::Number(nv) => {
                                        if matches!(exact_int_key(&nv.text), Some(_)) {
                                            int_count += 1;
                                        } else {
                                            break 'find_19 false;
                                        }
                                    }
                                    Value::Str(..) | Value::List(..) | Value::Object(_) => {}
                                }
                            }
                            true
                        };
                        if hay_exact_nums {
                            let mut ints: Set<i64> = rt::Set::<i64>::with_capacity(int_count * 2);
                            for k in 0..hi.len() as u64 {
                                if let Value::Number(nv) = &hi[k as usize] {
                                    if let Some(n) = exact_int_key(&nv.text) {
                                        let _ = ints.insert(n);
                                    }
                                }
                            }
                            for i in 0..ni.len() as u64 {
                                let hit: bool = match &ni[i as usize] {
                                    Value::Null => has_null,
                                    Value::Bool(bv) => {
                                        if *bv {
                                            has_true
                                        } else {
                                            has_false
                                        }
                                    }
                                    Value::Number(nv) => {
                                        if int_count == 0 {
                                            false
                                        } else {
                                            match exact_int_key(&nv.text) {
                                                Some(n) => ints.contains(&n),
                                                None => {
                                                    let found: bool = 'find_23: {
                                                        for k in 0..hi.len() as u64 {
                                                            if let Value::Number(hv) =
                                                                &hi[k as usize]
                                                                && number_eq(&hv.text, &nv.text)
                                                            {
                                                                break 'find_23 true;
                                                            }
                                                        }
                                                        false
                                                    };
                                                    found
                                                }
                                            }
                                        }
                                    }
                                    Value::Str(..) | Value::List(..) | Value::Object(_) => false,
                                };
                                if !hit {
                                    return Ok(false);
                                }
                            }
                            return Ok(true);
                        }
                    }
                }
                for i in 0..ni.len() as u64 {
                    let hit: bool = 'find_26: {
                        for k in 0..hi.len() as u64 {
                            if contains_value_at(
                                &hi[k as usize],
                                &ni[i as usize],
                                depth + 1,
                                call_depth,
                            )? {
                                break 'find_26 true;
                            }
                        }
                        false
                    };
                    if !hit {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        },
        Value::Object(JsonObj {
            keys: hk,
            values: hv,
            index: hi,
        }) => match needle {
            Value::Object(JsonObj {
                keys: nk,
                values: nv,
                index: ni,
            }) => {
                if (hk.len() as u64) <= OBJ_MAP_THRESHOLD && (nk.len() as u64) <= OBJ_MAP_THRESHOLD
                {
                    for i in 0..nk.len() as u64 {
                        let k = &nk[i as usize];
                        if let Some(last_i) = object_find_idx(nk, k) {
                            if last_i == i {
                                match object_find_idx(hk, k) {
                                    None => return Ok(false),
                                    Some(hi_idx) => {
                                        if !contains_value_at(
                                            &hv[hi_idx as usize],
                                            &nv[i as usize],
                                            depth + 1,
                                            call_depth,
                                        )? {
                                            return Ok(false);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    return Ok(true);
                }
                let need_h: bool =
                    hk.len() as u64 > OBJ_MAP_THRESHOLD && nk.len() > 2 && !obj_index_valid(hk, hi);
                let need_n: bool = nk.len() as u64 > OBJ_MAP_THRESHOLD && !obj_index_valid(nk, ni);
                if (!need_h || obj_index_cap(hk.len() as u64) != 0)
                    && (!need_n || obj_index_cap(nk.len() as u64) != 0)
                {
                    if !need_h && !need_n {
                        return obj_contains_indexed(hk, hv, hi, nk, nv, ni, depth, call_depth);
                    }
                    if need_h && !need_n {
                        let sh: Vec<u32> = build_obj_index(hk);
                        return obj_contains_indexed(hk, hv, &sh, nk, nv, ni, depth, call_depth);
                    }
                    if !need_h && need_n {
                        let sn: Vec<u32> = build_obj_index(nk);
                        return obj_contains_indexed(hk, hv, hi, nk, nv, &sn, depth, call_depth);
                    }
                    let sh: Vec<u32> = build_obj_index(hk);
                    let sn: Vec<u32> = build_obj_index(nk);
                    return obj_contains_indexed(hk, hv, &sh, nk, nv, &sn, depth, call_depth);
                }
                let hm: Map<Str, u64> = key_last_map(hk);
                let nm: Map<Str, u64> = key_last_map(nk);
                for i in 0..nk.len() as u64 {
                    let k = &nk[i as usize];
                    if let Some(last_i) = nm.lookup_str(k) {
                        if last_i == i {
                            match hm.lookup_str(k) {
                                None => return Ok(false),
                                Some(hi_idx) => {
                                    if !contains_value_at(
                                        &hv[hi_idx as usize],
                                        &nv[i as usize],
                                        depth + 1,
                                        call_depth,
                                    )? {
                                        return Ok(false);
                                    }
                                }
                            }
                        }
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        },
        _ => Ok(value_eq(hay, needle)),
    }
}

pub(crate) fn join_items(items: &Vec<Value>, sep: &Value) -> Result<Str, Fault> {
    let mut b = Bytes::with_capacity((items.len() as u64 * 4) as usize);
    for i in 0..items.len() as u64 {
        if i > 0 {
            match sep {
                Value::Null => {}
                Value::Str(text) => rt::push_bytes(&mut b, text.as_bytes()),
                _ => {
                    return Err(arithmetic_fault(
                        &Value::Str(bytes_to_str(&b).unwrap_or_default()),
                        sep,
                        "added",
                    ));
                }
            }
        }
        match &items[i as usize] {
            Value::Null => {}
            Value::Str(text) => rt::push_bytes(&mut b, text.as_bytes()),
            Value::Number(n) => push_number_text(&mut b, &n.text),
            Value::Bool(value) => {
                rt::push_bytes(&mut b, (if *value { "true" } else { "false" }).as_bytes())
            }
            other => {
                return Err(arithmetic_fault(
                    &Value::Str(bytes_to_str(&b).unwrap_or_default()),
                    other,
                    "added",
                ));
            }
        }
    }
    Ok(bytes_to_str(&b).unwrap_or_default())
}

pub(crate) fn join_value(input: &Value, sep: &Value) -> Result<Value, Fault> {
    let text = match input {
        Value::List(items) => join_items(items, sep)?,
        Value::Object(JsonObj { values, .. }) => join_items(values, sep)?,
        _ => {
            return Err(runtime(&rt::text(&[
                &"Cannot iterate over ",
                &describe(input),
            ])));
        }
    };
    Ok(Value::Str(text))
}

pub(crate) fn combinations_by_into(
    ast: &mut Ast,
    arg: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    let n = total_picks(ast, arg, input)?;
    combinations_into(ast, input, Some(n), out)
}

/// `nth(n)` is `.[n]`: the argument is a key or index evaluated against the input.
/// A two-argument builtin whose result the caller wants to collect.
pub(crate) fn builtin2_into(
    ast: &mut Ast,
    op: Builtin,
    a: NodeId,
    b: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    if math_pair(op) {
        math_binary_into(ast, op, a, b, input, out)?;
        return Ok(());
    }
    match op {
        Builtin::Limit => limit_by_into(ast, a, b, input, out),
        Builtin::Nth => nth_by_into(ast, a, b, input, out),
        Builtin::Until => until_by_into(ast, a, b, input, out),
        Builtin::While => while_by_into(ast, a, b, input, out),
        Builtin::Any => any_all_into(ast, Some(a), Some(b), input, false, out),
        Builtin::All => any_all_into(ast, Some(a), Some(b), input, true, out),
        Builtin::InStream => in_stream_into(ast, a, Some(b), input, out),
        Builtin::IndexStream => index_stream_into(ast, Some(a), b, input, out),
        Builtin::JoinIndex => join_index_into(ast, a, b, input, out),
        Builtin::Setpath => setpath_into(ast, a, b, input, out),
        Builtin::Skip => skip_by_into(ast, a, b, input, out),
        Builtin::Recurse => recurse_all_into(ast, Some(a), Some(b), input, out),
        _ => Err(runtime("internal: invalid two-argument builtin")),
    }
}

/// The other three-argument builtins run through the product walker.
pub(crate) fn builtin3_into(
    ast: &mut Ast,
    op: Builtin,
    a: NodeId,
    b: NodeId,
    c: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match op {
        Builtin::JoinIndex => join_stream_into(ast, a, b, c, None, input, out),
        _ => Err(runtime("internal: invalid three-argument builtin")),
    }
}

/// A four-argument builtin call: `JOIN($idx; stream; idx_expr; join_expr)`.
pub(crate) fn builtin4_into(
    ast: &mut Ast,
    op: Builtin,
    a: NodeId,
    b: NodeId,
    c: NodeId,
    d: NodeId,
    input: &Value,
    out: &mut Vec<Value>,
) -> Result<(), Fault> {
    match op {
        Builtin::JoinIndex => join_stream_into(ast, a, b, c, Some(d), input, out),
        _ => Err(runtime("wrong number of arguments to a function")),
    }
}
