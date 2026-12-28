//! `apps/bjq/value.blood`.
use crate::*;

/// Object payload wrapped in a 1-field struct so `Value.Object(JsonObj)` moves its Zero-RC
/// buffers (`keys`, `values`, and `index`) in O(1) with zero `@__blood_retain` deep-copies.
/// Large decoded objects and frequently edited objects can carry an open-addressed `index`
/// (`0` = empty, `pos + 1` = `keys.get(pos)`) so member reads and updates are both O(1).
#[derive(Clone, Debug)]
pub(crate) struct JsonObj {
    pub keys: Vec<Str>,
    pub values: Vec<Value>,
    pub index: Vec<u32>,
}
impl rt::deep::Hollow for JsonObj {
    #[inline]
    fn hollow() -> JsonObj {
        JsonObj {
            keys: rt::deep::Hollow::hollow(),
            values: rt::deep::Hollow::hollow(),
            index: rt::deep::Hollow::hollow(),
        }
    }
}

/// Runtime JSON value with 0- or 1-field enum variants for O(1) Zero-RC moves.
#[derive(Debug)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Number(Number),
    Str(Str),
    List(Vec<Value>),
    Object(JsonObj),
}
impl rt::deep::Hollow for Value {
    #[inline]
    fn hollow() -> Value {
        Value::Null
    }
}
impl rt::deep::Deep for Value {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            Value::List(y0_0) => !y0_0.is_empty(),
            Value::Object(y0_0) => !y0_0.values.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Value>>) {
        match self {
            Value::List(y0_0) => {
                rt::deep::free_list(y0_0, todo);
            }
            Value::Object(y0_0) => {
                rt::deep::free_list(&mut (*y0_0).values, todo);
            }
            _ => {}
        }
    }
}
impl Drop for Value {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}
impl rt::deep::DeepCopy for Value {
    fn bare(&self) -> Value {
        match self {
            Value::Null => Value::Null,
            Value::Bool(a0) => Value::Bool(*a0),
            Value::Number(a0) => Value::Number(a0.clone()),
            Value::Str(a0) => Value::Str(a0.clone()),
            Value::List(_) => Value::List(Vec::new()),
            Value::Object(a0) => Value::Object(JsonObj {
                keys: a0.keys.clone(),
                values: Vec::new(),
                index: a0.index.clone(),
            }),
        }
    }
    fn copy_children<'a>(
        &'a self,
        to: &'a mut Value,
        todo: &mut Option<Vec<rt::deep::Pair<'a, Value>>>,
    ) {
        match (self, to) {
            (Value::List(a0), Value::List(b0)) => {
                rt::deep::copy_list(a0, b0, todo);
            }
            (Value::Object(a0), Value::Object(b0)) => {
                rt::deep::copy_list(&a0.values, &mut b0.values, todo);
            }
            _ => {}
        }
    }
}
impl Clone for Value {
    #[inline]
    fn clone(&self) -> Value {
        rt::deep::copy(self)
    }
}

/// Small decoded objects discard the scratch index after duplicate detection.
/// `ObjAccum` can build one again on the first write.
pub(crate) const DECODE_INDEX_THRESHOLD: u64 = 256;

pub(crate) const OBJ_INDEX_MAX_KEYS: u64 = 1073741823;

#[inline]
pub(crate) fn obj_index_cap(n: u64) -> u64 {
    if n < OBJ_MAP_THRESHOLD || n > OBJ_INDEX_MAX_KEYS {
        return 0;
    }
    let mut c: u64 = 32;
    let need: u64 = n << 1u64;
    while c < need {
        c = c << 1u64;
    }
    c
}

#[inline]
pub(crate) fn obj_key_slot_hash(key: &str) -> u64 {
    rt::Hash::hash(key)
        .wrapping_mul(0x9E3779B97F4A7C15)
        .rotate_right(32 as u32)
}

pub(crate) fn obj_index_put(keys: &Vec<Str>, index: &mut Vec<u32>, key: &str, pos: u64) {
    let cap: u64 = index.len() as u64;
    if cap == 0 {
        return;
    }
    let mask: u64 = cap.wrapping_sub(1);
    let mut slot: u64 = obj_key_slot_hash(key) & mask;
    let entry: u32 = pos.wrapping_add(1) as u32;
    loop {
        let cur: u32 = index[slot as usize];
        if cur == 0 {
            index[slot as usize] = entry;
            return;
        }
        let existing: u64 = (cur as u64).wrapping_sub(1);
        if keys[existing as usize] == *key {
            index[slot as usize] = entry;
            return;
        }
        slot = slot.wrapping_add(1) & mask;
    }
}

pub(crate) fn build_obj_index(keys: &Vec<Str>) -> Vec<u32> {
    let n: u64 = keys.len() as u64;
    let cap: u64 = obj_index_cap(n);
    if cap == 0 {
        return Vec::new();
    }
    let mut index: Vec<u32> = vec![0; cap as usize];
    for i in 0..n {
        obj_index_put(keys, &mut index, &keys[i as usize], i);
    }
    index
}

pub(crate) fn obj_parts_find_idx(keys: &Vec<Str>, index: &Vec<u32>, key: &str) -> Option<u64> {
    let cap: u64 = index.len() as u64;
    if cap != 0 && cap == obj_index_cap(keys.len() as u64) {
        let mask: u64 = cap.wrapping_sub(1);
        let mut slot: u64 = obj_key_slot_hash(key) & mask;
        loop {
            let cur: u32 = index[slot as usize];
            if cur == 0 {
                return None;
            }
            let pos: u64 = (cur as u64).wrapping_sub(1);
            if pos < keys.len() as u64 && keys[pos as usize] == *key {
                return Some(pos);
            }
            slot = slot.wrapping_add(1) & mask;
        }
    }
    object_find_idx(keys, key)
}

#[inline]
pub(crate) fn json_obj_find_idx(obj: &JsonObj, key: &str) -> Option<u64> {
    obj_parts_find_idx(&obj.keys, &obj.index, key)
}

pub(crate) fn drop_object_buffers(_keys: Vec<Str>, values: Vec<Value>) {
    drop_value_iter(list_of(values));
}

/// One static slice bound: exact `i64` for plain integers or `f64` for fractional/exponent bounds
/// so jq 1.7's `floor(start)` / `ceil(end)` rounding applies accurately.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SliceBound {
    Int(i64),
    Float(f64),
}

/// Reverses a value buffer in place using bitwise swaps (zero element clones).
pub(crate) fn reverse_buf(b: &mut Vec<Value>) {
    let n: u64 = b.len() as u64;
    for i in 0..n / 2 {
        b.swap(i as usize, (n - 1 - i) as usize);
    }
}

/// An array value owning `items`. A buffer taken out of a document is handed back through this
/// call: passing it to an owned parameter is where the borrow becomes an owner again.
pub(crate) fn list_of(items: Vec<Value>) -> Value {
    Value::List(items)
}

pub(crate) fn object_of_parts(keys: Vec<Str>, values: Vec<Value>, index: Vec<u32>) -> Value {
    Value::Object(JsonObj {
        keys,
        values,
        index,
    })
}

/// An object value owning `keys` and `values`, the pair `list_of` spells for arrays.
pub(crate) fn object_of(keys: Vec<Str>, values: Vec<Value>) -> Value {
    let index: Vec<u32> = if keys.len() as u64 >= DECODE_INDEX_THRESHOLD {
        build_obj_index(&keys)
    } else {
        Vec::new()
    };
    Value::Object(JsonObj {
        keys,
        values,
        index,
    })
}

#[derive(Debug)]
pub(crate) struct StrictListFrame {
    pub items: Vec<Value>,
}

#[derive(Debug)]
pub(crate) struct StrictObjFrame {
    pub keys: Vec<Str>,
    pub values: Vec<Value>,
    pub pending_key: Str,
}

#[derive(Debug)]
pub(crate) enum StrictFrame {
    List(StrictListFrame),
    Obj(StrictObjFrame),
}

pub(crate) fn drop_strict_frames(frames: Vec<StrictFrame>) {
    let mut fs = frames;
    while !fs.is_empty() {
        let f = fs.pop().expect("pop of an empty buffer");
        match f {
            StrictFrame::List(lf) => drop_value_iter(list_of(lf.items)),
            StrictFrame::Obj(of) => drop_object_buffers(of.keys, of.values),
        }
    }
}

#[inline]
pub(crate) fn strict_at_val_end(bytes: &[u8], i: u64) -> bool {
    if i >= bytes.len() as u64 {
        return true;
    }
    let c = bytes[i as usize];
    c == b' ' || c == b'\n' || c == b'\r' || c == b'\t' || c == b',' || c == b']' || c == b'}'
}

pub(crate) fn strict_bad_at(bytes: &[u8], at: u64, expected: &str) -> Bad {
    let mut probe = at;
    Bad {
        at,
        field: None,
        expected: rt::owned(&expected),
        found: rt::json::lex(bytes, &mut probe),
    }
}

pub(crate) fn strict_read_key(bytes: &[u8], at: &mut u64) -> Result<Str, Bad> {
    let key = rt::json::get_str(bytes, at)?;
    let cs = rt::json::skip_ws(bytes, *at);
    if cs >= bytes.len() as u64 || bytes[cs as usize] != b':' {
        return Err(strict_bad_at(bytes, cs, "`:`"));
    }
    *at = cs + 1;
    Ok(key)
}

/// Iterative heap-stack continuation for subtrees at nesting depth >= 16.
pub(crate) fn decode_deep_at(
    bytes: &[u8],
    at: &mut u64,
    base_depth: u64,
    cap: u64,
) -> Result<Value, Bad> {
    let n = bytes.len() as u64;
    let mut frames: Vec<StrictFrame> = Vec::new();
    let mut handoff = Vec::new();
    loop {
        let i = rt::json::skip_ws(bytes, *at);
        if i >= n {
            drop_strict_frames(frames);
            return Err(Bad {
                at: i,
                field: None,
                expected: Str::lit("a JSON value"),
                found: rt::json::Token::End,
            });
        }
        let c = bytes[i as usize];
        if c == b'[' {
            if base_depth + frames.len() as u64 >= cap {
                drop_strict_frames(frames);
                return Err(Bad {
                    at: i,
                    field: None,
                    expected: rt::text(&[&"at most ", &cap, &" levels of nesting"]),
                    found: rt::json::Token::OpenList,
                });
            }
            let p = rt::json::skip_ws(bytes, i + 1);
            if p < n && bytes[p as usize] == b']' {
                *at = p + 1;
                handoff.push_grown(list_of(Vec::new()));
            } else {
                frames.push_grown(StrictFrame::List(StrictListFrame { items: Vec::new() }));
                *at = p;
                continue;
            }
        } else if c == b'{' {
            if base_depth + frames.len() as u64 >= cap {
                drop_strict_frames(frames);
                return Err(Bad {
                    at: i,
                    field: None,
                    expected: rt::text(&[&"at most ", &cap, &" levels of nesting"]),
                    found: rt::json::Token::Open,
                });
            }
            let p = rt::json::skip_ws(bytes, i + 1);
            if p < n && bytes[p as usize] == b'}' {
                *at = p + 1;
                handoff.push_grown(object_of(Vec::new(), Vec::new()));
            } else {
                *at = p;
                let key = match strict_read_key(bytes, at) {
                    Ok(v) => v,
                    Err(err) => {
                        drop_strict_frames(frames);
                        return Err(err);
                    }
                };
                frames.push_grown(StrictFrame::Obj(StrictObjFrame {
                    keys: Vec::new(),
                    values: Vec::new(),
                    pending_key: key,
                }));
                continue;
            }
        } else if c == b'"' {
            *at = i;
            let s = match rt::json::get_str(bytes, at) {
                Ok(v) => v,
                Err(err) => {
                    drop_strict_frames(frames);
                    return Err(err);
                }
            };
            handoff.push_grown(Value::Str(s));
        } else if c == b'-' || (c >= b'0' && c <= b'9') {
            *at = i;
            let num = match <Number as rt::Json>::from_json(bytes, at) {
                Ok(v) => v,
                Err(err) => {
                    drop_strict_frames(frames);
                    return Err(err);
                }
            };
            handoff.push_grown(Value::Number(num));
        } else if c == b't'
            && i + 4 <= n
            && bytes[(i + 1) as usize] == b'r'
            && bytes[(i + 2) as usize] == b'u'
            && bytes[(i + 3) as usize] == b'e'
            && strict_at_val_end(bytes, i + 4)
        {
            *at = i + 4;
            handoff.push_grown(Value::Bool(true));
        } else if c == b'f'
            && i + 5 <= n
            && bytes[(i + 1) as usize] == b'a'
            && bytes[(i + 2) as usize] == b'l'
            && bytes[(i + 3) as usize] == b's'
            && bytes[(i + 4) as usize] == b'e'
            && strict_at_val_end(bytes, i + 5)
        {
            *at = i + 5;
            handoff.push_grown(Value::Bool(false));
        } else if c == b'n'
            && i + 4 <= n
            && bytes[(i + 1) as usize] == b'u'
            && bytes[(i + 2) as usize] == b'l'
            && bytes[(i + 3) as usize] == b'l'
            && strict_at_val_end(bytes, i + 4)
        {
            *at = i + 4;
            handoff.push_grown(Value::Null);
        } else {
            drop_strict_frames(frames);
            return Err(strict_bad_at(bytes, i, "a JSON value"));
        }
        let mut cur = handoff.pop().expect("pop of an empty buffer");
        let mut descend = false;
        while !frames.is_empty() {
            let top_f = frames.pop().expect("pop of an empty buffer");
            match top_f {
                StrictFrame::List(lf) => {
                    let mut b = lf.items;
                    if b.len() == 1 {
                        buf_reserve(&mut b, 4);
                    }
                    b.push_grown(cur);
                    cur = Value::Null;
                    let p = rt::json::skip_ws(bytes, *at);
                    if p < n && bytes[p as usize] == b',' {
                        *at = p + 1;
                        frames.push_grown(StrictFrame::List(StrictListFrame { items: b }));
                        descend = true;
                        break;
                    }
                    if p < n && bytes[p as usize] == b']' {
                        *at = p + 1;
                        cur = list_of(b);
                        continue;
                    }
                    drop_value_iter(list_of(b));
                    drop_strict_frames(frames);
                    return Err(strict_bad_at(bytes, p, "`,` or `]`"));
                }
                StrictFrame::Obj(of) => {
                    let mut ks = of.keys;
                    let mut vs = of.values;
                    let pk = &of.pending_key;
                    if ks.len() == 1 {
                        buf_reserve(&mut ks, 4);
                        buf_reserve(&mut vs, 4);
                    }
                    ks.push_grown(rt::owned(&pk));
                    vs.push_grown(cur);
                    cur = Value::Null;
                    let p = rt::json::skip_ws(bytes, *at);
                    if p < n && bytes[p as usize] == b',' {
                        *at = p + 1;
                        let next_key = match strict_read_key(bytes, at) {
                            Ok(v) => v,
                            Err(err) => {
                                drop_object_buffers(ks, vs);
                                drop_strict_frames(frames);
                                return Err(err);
                            }
                        };
                        frames.push_grown(StrictFrame::Obj(StrictObjFrame {
                            keys: ks,
                            values: vs,
                            pending_key: next_key,
                        }));
                        descend = true;
                        break;
                    }
                    if p < n && bytes[p as usize] == b'}' {
                        *at = p + 1;
                        cur = decoded_object(ks, vs);
                        continue;
                    }
                    drop_object_buffers(ks, vs);
                    drop_strict_frames(frames);
                    return Err(strict_bad_at(bytes, p, "`,` or `}`"));
                }
            }
        }
        if descend {
            continue;
        }
        return Ok(cur);
    }
}

/// Zero-frame fast path for shallow JSON (< 16 nesting levels), switching to `decode_deep_at` at depth 16.
pub(crate) fn decode_shallow_at(
    bytes: &[u8],
    at: &mut u64,
    depth: u64,
    cap: u64,
    deep: &mut bool,
) -> Result<Value, Bad> {
    if depth >= 16 {
        *deep = true;
        return decode_deep_at(bytes, at, depth, cap);
    }
    let n = bytes.len() as u64;
    let i = rt::json::skip_ws(bytes, *at);
    if i >= n {
        return Err(Bad {
            at: i,
            field: None,
            expected: Str::lit("a JSON value"),
            found: rt::json::Token::End,
        });
    }
    let c = bytes[i as usize];
    if c == b'{' {
        if depth >= cap {
            return Err(Bad {
                at: i,
                field: None,
                expected: rt::text(&[&"at most ", &cap, &" levels of nesting"]),
                found: rt::json::Token::Open,
            });
        }
        let p0 = rt::json::skip_ws(bytes, i + 1);
        if p0 < n && bytes[p0 as usize] == b'}' {
            *at = p0 + 1;
            return Ok(object_of(Vec::new(), Vec::new()));
        }
        *at = p0;
        let k0 = strict_read_key(bytes, at)?;
        let v0 = decode_shallow_at(bytes, at, depth + 1, cap, deep)?;
        let p1 = rt::json::skip_ws(bytes, *at);
        if p1 < n && bytes[p1 as usize] == b'}' {
            *at = p1 + 1;
            return Ok(object_of(vec![k0], vec![v0]));
        }
        if p1 >= n || bytes[p1 as usize] != b',' {
            drop_value_iter(v0);
            return Err(strict_bad_at(bytes, p1, "`,` or `}`"));
        }
        *at = p1 + 1;
        let mut ks = Vec::new();
        buf_reserve(&mut ks, 3);
        ks.push_grown(k0);
        let mut vs = Vec::new();
        buf_reserve(&mut vs, 3);
        vs.push_grown(v0);
        loop {
            let kn = match strict_read_key(bytes, at) {
                Ok(v) => v,
                Err(err) => {
                    drop_object_buffers(ks, vs);
                    return Err(err.clone());
                }
            };
            let vn = match decode_shallow_at(bytes, at, depth + 1, cap, deep) {
                Ok(v) => v,
                Err(err) => {
                    drop_object_buffers(ks, vs);
                    return Err(err);
                }
            };
            ks.push_grown(kn);
            vs.push_grown(vn);
            let pn = rt::json::skip_ws(bytes, *at);
            if pn < n && bytes[pn as usize] == b',' {
                *at = pn + 1;
                continue;
            }
            if pn < n && bytes[pn as usize] == b'}' {
                *at = pn + 1;
                return Ok(decoded_object(ks, vs));
            }
            drop_object_buffers(ks, vs);
            return Err(strict_bad_at(bytes, pn, "`,` or `}`"));
        }
    }
    if c == b'[' {
        if depth >= cap {
            return Err(Bad {
                at: i,
                field: None,
                expected: rt::text(&[&"at most ", &cap, &" levels of nesting"]),
                found: rt::json::Token::OpenList,
            });
        }
        let p0 = rt::json::skip_ws(bytes, i + 1);
        if p0 < n && bytes[p0 as usize] == b']' {
            *at = p0 + 1;
            return Ok(list_of(Vec::new()));
        }
        *at = p0;
        let v0 = decode_shallow_at(bytes, at, depth + 1, cap, deep)?;
        let p1 = rt::json::skip_ws(bytes, *at);
        if p1 < n && bytes[p1 as usize] == b']' {
            *at = p1 + 1;
            return Ok(list_of(vec![v0]));
        }
        if p1 >= n || bytes[p1 as usize] != b',' {
            drop_value_iter(v0);
            return Err(strict_bad_at(bytes, p1, "`,` or `]`"));
        }
        *at = p1 + 1;
        let mut b = Vec::new();
        buf_reserve(&mut b, 4);
        b.push_grown(v0);
        loop {
            let vn = match decode_shallow_at(bytes, at, depth + 1, cap, deep) {
                Ok(v) => v,
                Err(err) => {
                    drop_value_iter(list_of(b));
                    return Err(err);
                }
            };
            b.push_grown(vn);
            let pn = rt::json::skip_ws(bytes, *at);
            if pn < n && bytes[pn as usize] == b',' {
                *at = pn + 1;
                continue;
            }
            if pn < n && bytes[pn as usize] == b']' {
                *at = pn + 1;
                return Ok(list_of(b));
            }
            drop_value_iter(list_of(b));
            return Err(strict_bad_at(bytes, pn, "`,` or `]`"));
        }
    }
    if c == b'"' {
        *at = i;
        let s = rt::json::get_str(bytes, at)?;
        return Ok(Value::Str(s));
    }
    if c == b'-' || (c >= b'0' && c <= b'9') {
        *at = i;
        let num = <Number as rt::Json>::from_json(bytes, at)?;
        return Ok(Value::Number(num));
    }
    if c == b't'
        && i + 4 <= n
        && bytes[(i + 1) as usize] == b'r'
        && bytes[(i + 2) as usize] == b'u'
        && bytes[(i + 3) as usize] == b'e'
        && strict_at_val_end(bytes, i + 4)
    {
        *at = i + 4;
        return Ok(Value::Bool(true));
    }
    if c == b'f'
        && i + 5 <= n
        && bytes[(i + 1) as usize] == b'a'
        && bytes[(i + 2) as usize] == b'l'
        && bytes[(i + 3) as usize] == b's'
        && bytes[(i + 4) as usize] == b'e'
        && strict_at_val_end(bytes, i + 5)
    {
        *at = i + 5;
        return Ok(Value::Bool(false));
    }
    if c == b'n'
        && i + 4 <= n
        && bytes[(i + 1) as usize] == b'u'
        && bytes[(i + 2) as usize] == b'l'
        && bytes[(i + 3) as usize] == b'l'
        && strict_at_val_end(bytes, i + 4)
    {
        *at = i + 4;
        return Ok(Value::Null);
    }
    Err(strict_bad_at(bytes, i, "a JSON value"))
}

/// Bounded-native-stack RFC 8259 decoder into `bjq.Value` with configurable `max_depth`.
pub(crate) fn decode_value_bytes_strict_depth(
    bytes: &[u8],
    max_depth: u64,
) -> Result<(Value, bool), Bad> {
    let cap = max_depth.min(MAX_DOCUMENT_DEPTH);
    let mut at: u64 = 0;
    let mut deep: bool = false;
    let cur = decode_shallow_at(bytes, &mut at, 0, cap, &mut deep)?;
    let tail = rt::json::skip_ws(bytes, at);
    if tail != bytes.len() as u64 {
        drop_value_iter(cur);
        return Err(strict_bad_at(bytes, tail, "end of input"));
    }
    Ok((cur, !deep))
}

pub(crate) fn decode_value_bytes_strict(bytes: &[u8], max_depth: u64) -> Result<Value, Bad> {
    let (v, _) = decode_value_bytes_strict_depth(bytes, max_depth)?;
    Ok(v)
}

pub(crate) fn decode_strict_str(text: &str) -> Result<Value, Bad> {
    let raw = text.as_bytes().to_vec();
    decode_value_bytes_strict(&raw, rt::json::MAX_DEPTH)
}
