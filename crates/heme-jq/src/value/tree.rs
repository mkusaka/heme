//! `apps/bjq/value/tree.blood`.
use crate::*;

/// Reverses a name buffer in place using bitwise swaps, the same pass `reverse_buf` makes for
/// values: the two are read together wherever an object's members are walked from the back.
pub(crate) fn reverse_names(b: &mut Vec<Str>) {
    let n: u64 = b.len() as u64;
    for i in 0..n / 2 {
        b.swap(i as usize, (n - 1 - i) as usize);
    }
}

/// Moves every element of `src` onto the back of `dst` in original order with zero clones.
pub(crate) fn move_buf_into(src: Vec<Value>, dst: &mut Vec<Value>) {
    let mut s: Vec<Value> = src;
    if dst.is_empty() {
        *dst = s;
        return;
    }
    let n: u64 = s.len() as u64;
    if n == 0 {
        return;
    }
    if n == 1 {
        dst.push_grown(s.pop().expect("pop of an empty buffer"));
        return;
    }
    buf_reserve(dst, n);
    reverse_buf(&mut s);
    while !s.is_empty() {
        dst.push_grown(s.pop().expect("pop of an empty buffer"));
    }
}

/// Extracts `b[at]` in O(1) and leaves `Value.Null` in its slot so remaining indices stay valid
/// and dropping `b` never recurses into already-visited children.
#[inline]
pub(crate) fn take_slot_null(b: &mut Vec<Value>, at: u64) -> Value {
    b.push_grown(Value::Null);
    let last = b.len() as u64 - 1;
    b.swap(at as usize, last as usize);
    b.pop().expect("pop of an empty buffer")
}

/// Drops an arbitrarily deep `Value` iteratively in O(1) native stack so rejecting an oversized
/// tree never overflows generated recursive drop glue (zero heap allocation when depth < 64).
pub(crate) fn drop_value_iter(v: Value) {
    if !has_depth_at_least(&v, FAST_WALK_DEPTH) {
        return;
    }
    let mut work = vec![v];
    while !work.is_empty() {
        let mut cur = work.pop().expect("pop of an empty buffer");
        match &mut cur {
            Value::List(items) => {
                let items = rt::deep::take(items);
                let mut b = items;
                while !b.is_empty() {
                    work.push_grown(b.pop().expect("pop of an empty buffer"));
                }
            }
            Value::Object(obj) => {
                let obj = rt::deep::take(obj);
                let mut b = obj.values;
                while !b.is_empty() {
                    work.push_grown(b.pop().expect("pop of an empty buffer"));
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn truncate_vec_values_iter(vec: &mut Vec<Value>, target: u64) {
    while vec.len() as u64 > target {
        drop_value_iter(vec.pop().expect("pop of an empty buffer"));
    }
}

#[derive(Debug)]
pub(crate) struct CloneFrame {
    pub(crate) is_obj: bool,
    pub(crate) len: u64,
    pub(crate) at: u64,
    pub(crate) dst_keys: Vec<Str>,
    pub(crate) dst_vals: Vec<Value>,
    pub(crate) dst_idx: Vec<u32>,
}

pub(crate) fn prepare_clone_container(
    v: &Value,
    kbox: &mut Vec<Vec<Str>>,
    lbox: &mut Vec<Vec<Value>>,
    ibox: &mut Vec<Vec<u32>>,
) -> (bool, u64) {
    match v {
        Value::List(items) => {
            let n = items.len() as u64;
            let mut dv = Vec::new();
            buf_reserve(&mut dv, n);
            kbox.push_grown(Vec::new());
            lbox.push_grown(dv);
            ibox.push_grown(Vec::new());
            (false, n)
        }
        Value::Object(obj) => {
            let n = obj.keys.len() as u64;
            let mut dk = Vec::new();
            buf_reserve(&mut dk, n);
            for i in 0..n {
                dk.push_grown(obj.keys[i as usize].clone());
            }
            let mut dv = Vec::new();
            buf_reserve(&mut dv, n);
            kbox.push_grown(dk);
            lbox.push_grown(dv);
            ibox.push_grown(rt::clone_vec(&obj.index));
            (true, n)
        }
        _ => {
            kbox.push_grown(Vec::new());
            lbox.push_grown(Vec::new());
            ibox.push_grown(Vec::new());
            (false, 0)
        }
    }
}

pub(crate) fn unpack_clone_frame(
    f: CloneFrame,
    kbox: &mut Vec<Vec<Str>>,
    lbox: &mut Vec<Vec<Value>>,
    ibox: &mut Vec<Vec<u32>>,
) -> (bool, u64, u64) {
    let is_obj = f.is_obj;
    let n = f.len;
    let at = f.at;
    let dk = f.dst_keys;
    let dv = f.dst_vals;
    let di = f.dst_idx;
    kbox.push_grown(dk);
    lbox.push_grown(dv);
    ibox.push_grown(di);
    (is_obj, n, at)
}

pub(crate) fn clone_value_deep(root: &Value) -> Value {
    if !has_depth_at_least(root, 8) {
        return root.clone();
    }
    let mut frames: Vec<CloneFrame> = Vec::new();
    let mut slices: Vec<&[Value]> = Vec::new();
    let mut cursor: Vec<u64> = Vec::new();
    let mut kbox: Vec<Vec<Str>> = Vec::new();
    let mut lbox: Vec<Vec<Value>> = Vec::new();
    let mut ibox: Vec<Vec<u32>> = Vec::new();
    let mut handoff = Vec::new();
    let empty_vals: &[Value] = &[];
    let (root_obj, root_n) = prepare_clone_container(root, &mut kbox, &mut lbox, &mut ibox);
    let rdk = kbox.pop().expect("pop of an empty buffer");
    let mut rdv = lbox.pop().expect("pop of an empty buffer");
    let rdi = ibox.pop().expect("pop of an empty buffer");
    let root_slice = match root {
        Value::List(items) => &items[..items.len()],
        Value::Object(obj) => &obj.values[..obj.values.len()],
        _ => empty_vals,
    };
    let mut rat: u64 = 0;
    let mut root_deep: Option<u64> = None;
    while rat < root_n {
        if !has_depth_at_least(&root_slice[rat as usize], 8) {
            rdv.push_grown(root_slice[rat as usize].clone());
            rat += 1;
        } else {
            root_deep = Some(rat);
            break;
        }
    }
    if let Some(da) = root_deep {
        frames.push_grown(CloneFrame {
            is_obj: root_obj,
            len: root_n,
            at: da + 1,
            dst_keys: rdk,
            dst_vals: rdv,
            dst_idx: rdi,
        });
        slices.push_grown(root_slice);
        cursor.push_grown(da);
    } else {
        return if root_obj {
            object_of_parts(rdk, rdv, rdi)
        } else {
            let _k = rdk;
            let _i = rdi;
            Value::List(rdv)
        };
    }
    loop {
        loop {
            let top_s = slices[slices.len() - 1];
            let last_idx = cursor[cursor.len() - 1];
            if !has_depth_at_least(&top_s[last_idx as usize], 8) {
                handoff.push_grown(top_s[last_idx as usize].clone());
                break;
            }
            let (is_obj, n) =
                prepare_clone_container(&top_s[last_idx as usize], &mut kbox, &mut lbox, &mut ibox);
            let dk = kbox.pop().expect("pop of an empty buffer");
            let mut dv = lbox.pop().expect("pop of an empty buffer");
            let di = ibox.pop().expect("pop of an empty buffer");
            let next_s = match &top_s[last_idx as usize] {
                Value::List(items) => &items[..items.len()],
                Value::Object(obj) => &obj.values[..obj.values.len()],
                _ => empty_vals,
            };
            let mut at: u64 = 0;
            let mut deep_opt: Option<u64> = None;
            while at < n {
                if !has_depth_at_least(&next_s[at as usize], 8) {
                    dv.push_grown(next_s[at as usize].clone());
                    at += 1;
                } else {
                    deep_opt = Some(at);
                    break;
                }
            }
            if let Some(da) = deep_opt {
                frames.push_grown(CloneFrame {
                    is_obj,
                    len: n,
                    at: da + 1,
                    dst_keys: dk,
                    dst_vals: dv,
                    dst_idx: di,
                });
                slices.push_grown(next_s);
                cursor.push_grown(da);
                continue;
            } else {
                handoff.push_grown(if is_obj {
                    object_of_parts(dk, dv, di)
                } else {
                    let _k = dk;
                    let _i = di;
                    Value::List(dv)
                });
                break;
            }
        }
        let mut stepped = false;
        while !frames.is_empty() {
            let built = handoff.pop().expect("pop of an empty buffer");
            let (is_obj, n, at0) = unpack_clone_frame(
                frames.pop().expect("pop of an empty buffer"),
                &mut kbox,
                &mut lbox,
                &mut ibox,
            );
            let mut at = at0;
            cursor.truncate(cursor.len() - 1);
            let parent_s = slices[slices.len() - 1];
            let dk = kbox.pop().expect("pop of an empty buffer");
            let mut dv = lbox.pop().expect("pop of an empty buffer");
            let di = ibox.pop().expect("pop of an empty buffer");
            dv.push_grown(built);
            let mut deep_opt: Option<u64> = None;
            while at < n {
                if !has_depth_at_least(&parent_s[at as usize], 8) {
                    dv.push_grown(parent_s[at as usize].clone());
                    at += 1;
                } else {
                    deep_opt = Some(at);
                    break;
                }
            }
            if let Some(da) = deep_opt {
                frames.push_grown(CloneFrame {
                    is_obj,
                    len: n,
                    at: da + 1,
                    dst_keys: dk,
                    dst_vals: dv,
                    dst_idx: di,
                });
                cursor.push_grown(da);
                stepped = true;
                break;
            } else {
                let _ = slices.pop().expect("pop of an empty buffer");
                handoff.push_grown(if is_obj {
                    object_of_parts(dk, dv, di)
                } else {
                    let _k = dk;
                    let _i = di;
                    Value::List(dv)
                });
            }
        }
        if !stepped {
            return handoff.pop().expect("pop of an empty buffer");
        }
    }
}

#[inline]
pub(crate) fn clone_value(v: &Value) -> Value {
    if !has_depth_at_least(v, FAST_WALK_DEPTH) {
        return v.clone();
    }
    clone_value_deep(v)
}

#[derive(Debug)]
pub(crate) struct WalkIterListFrame {
    pub(crate) items: Vec<Value>,
    pub(crate) at: u64,
}

#[derive(Debug)]
pub(crate) struct WalkIterObjFrame {
    pub(crate) keys: Vec<Str>,
    pub(crate) values: Vec<Value>,
    pub(crate) at: u64,
}

#[derive(Debug)]
pub(crate) enum WalkFrame {
    List(WalkIterListFrame),
    Obj(WalkIterObjFrame),
}

pub(crate) fn walk_iter_list(items: Vec<Value>, at: u64) -> WalkFrame {
    WalkFrame::List(WalkIterListFrame { items, at })
}

pub(crate) fn walk_iter_obj(keys: Vec<Str>, values: Vec<Value>, at: u64) -> WalkFrame {
    WalkFrame::Obj(WalkIterObjFrame { keys, values, at })
}

#[derive(Debug)]
pub(crate) enum WalkDescend {
    Child {
        value: Value,
        step: Option<PathStep>,
    },
    Leaf(Value),
}

#[derive(Debug)]
pub(crate) enum WalkNext {
    Child {
        value: Value,
        step: Option<PathStep>,
    },
    Done,
}

/// Descends into a non-empty list or object, pushing its remaining frame and returning its first
/// child (plus its [[PathStep]] when `track_path` is true); returns `Leaf` otherwise.
pub(crate) fn walk_descend(
    mut v: Value,
    track_path: bool,
    frames: &mut Vec<WalkFrame>,
) -> WalkDescend {
    match &mut v {
        Value::List(items) => {
            let items = rt::deep::take(items);
            if items.is_empty() {
                WalkDescend::Leaf(Value::List(items))
            } else {
                let mut b = items;
                let first = take_slot_null(&mut b, 0);
                frames.push_grown(walk_iter_list(b, 1));
                let step: Option<PathStep> = if track_path {
                    Some(array_step(0))
                } else {
                    None
                };
                WalkDescend::Child { value: first, step }
            }
        }
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            if obj.keys.is_empty() {
                WalkDescend::Leaf(Value::Object(obj))
            } else {
                let ks = obj.keys;
                let mut vs = obj.values;
                let step: Option<PathStep> = if track_path {
                    Some(PathStep::Key(ks[0].clone()))
                } else {
                    None
                };
                let first = take_slot_null(&mut vs, 0);
                frames.push_grown(walk_iter_obj(ks, vs, 1));
                WalkDescend::Child { value: first, step }
            }
        }
        other => {
            let other = rt::deep::take(other);
            WalkDescend::Leaf(other)
        }
    }
}

/// Pops the top [[WalkFrame]] and advances it to its next sibling, pushing the updated frame back
/// and returning the child (plus its [[PathStep]] when `track_path` is true), or `Done` if empty.
pub(crate) fn walk_pop_next(frames: &mut Vec<WalkFrame>, track_path: bool) -> WalkNext {
    if frames.is_empty() {
        return WalkNext::Done;
    }
    match frames.pop().expect("pop of an empty buffer") {
        WalkFrame::List(lf) => {
            let mut b = lf.items;
            let idx = lf.at;
            if idx >= b.len() as u64 {
                return WalkNext::Done;
            }
            let next = take_slot_null(&mut b, idx);
            frames.push_grown(walk_iter_list(b, idx + 1));
            let step: Option<PathStep> = if track_path {
                Some(array_step(idx as i64))
            } else {
                None
            };
            WalkNext::Child { value: next, step }
        }
        WalkFrame::Obj(of) => {
            let ks = of.keys;
            let mut vs = of.values;
            let idx = of.at;
            if idx >= ks.len() as u64 {
                return WalkNext::Done;
            }
            let step: Option<PathStep> = if track_path {
                Some(PathStep::Key(ks[idx as usize].clone()))
            } else {
                None
            };
            let next = take_slot_null(&mut vs, idx);
            frames.push_grown(walk_iter_obj(ks, vs, idx + 1));
            WalkNext::Child { value: next, step }
        }
    }
}

pub(crate) fn walk_descend_path(
    v: Value,
    frames: &mut Vec<WalkFrame>,
    prefix: &mut Vec<PathStep>,
) -> Option<Value> {
    let res = walk_descend(v, true, frames);
    let WalkDescend::Child { value, step } = res else {
        return None;
    };
    if let Some(s) = step {
        prefix.push_grown(s);
    }
    Some(value)
}

pub(crate) fn walk_pop_next_path(
    frames: &mut Vec<WalkFrame>,
    prefix: &mut Vec<PathStep>,
) -> Option<Value> {
    let res = walk_pop_next(frames, true);
    let WalkNext::Child { value, step } = res else {
        return None;
    };
    if let Some(s) = step {
        prefix.push_grown(s);
    }
    Some(value)
}

pub(crate) fn drop_walk_frames(frames: Vec<WalkFrame>) {
    let mut fs = frames;
    while !fs.is_empty() {
        let f = fs.pop().expect("pop of an empty buffer");
        match f {
            WalkFrame::List(lf) => drop_value_iter(list_of(lf.items)),
            WalkFrame::Obj(of) => drop_object_buffers(of.keys, of.values),
        }
    }
}

#[inline(always)]
pub(crate) fn has_depth_at_least(v: &Value, rem: u64) -> bool {
    if rem == 0 {
        return true;
    }
    match v {
        Value::List(items) => any_depth_at_least(items, rem - 1),
        Value::Object(JsonObj { values, .. }) => any_depth_at_least(values, rem - 1),
        _ => false,
    }
}

/// The loop of [`has_depth_at_least`]. In a function of its own: otherwise the compiler makes one function of both again,
/// and each leaf costs a call.
#[inline(never)]
fn any_depth_at_least(s: &[Value], rem: u64) -> bool {
    s.iter().any(|v| has_depth_at_least(v, rem))
}

#[derive(Debug)]
pub(crate) struct RestoreListFrame {
    pub(crate) items: Vec<Value>,
    pub(crate) at: u64,
}

#[derive(Debug)]
pub(crate) struct RestoreObjFrame {
    pub(crate) keys: Vec<Str>,
    pub(crate) values: Vec<Value>,
    pub(crate) index: Vec<u32>,
    pub(crate) at: u64,
}

#[derive(Debug)]
pub(crate) enum RestoreFrame {
    List(RestoreListFrame),
    Obj(RestoreObjFrame),
}

pub(crate) fn restore_list_frame(items: Vec<Value>, at: u64) -> RestoreFrame {
    RestoreFrame::List(RestoreListFrame { items, at })
}

pub(crate) fn restore_obj_frame(
    keys: Vec<Str>,
    values: Vec<Value>,
    index: Vec<u32>,
    at: u64,
) -> RestoreFrame {
    RestoreFrame::Obj(RestoreObjFrame {
        keys,
        values,
        index,
        at,
    })
}

pub(crate) fn drop_restore_frames(frames: Vec<RestoreFrame>) {
    let mut fs = frames;
    while !fs.is_empty() {
        let f = fs.pop().expect("pop of an empty buffer");
        match f {
            RestoreFrame::List(lf) => drop_value_iter(list_of(lf.items)),
            RestoreFrame::Obj(of) => drop_object_buffers(of.keys, of.values),
        }
    }
}

/// Unpacks a non-empty container into `frames` AFTER dropping `v` so `take_slot` mutates with
/// `rc == 1` (zero COW deep-clones), pushing the next value onto `handoff`.
/// Returns `0` for leaf, `1` for descend, `2` if `frames.len() >= limit` (after dropping `v`).
pub(crate) fn step_owned_depth(
    mut v: Value,
    limit: u64,
    lbox: &mut Vec<Vec<Value>>,
    kbox: &mut Vec<Vec<Str>>,
    ibox: &mut Vec<Vec<u32>>,
    frames: &mut Vec<RestoreFrame>,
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
            let idx = obj.index;
            kbox.push_grown(ks);
            lbox.push_grown(vs);
            ibox.push_grown(idx);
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
        if frames.len() as u64 >= limit {
            drop_value_iter(list_of(b));
            return 2;
        }
        let child = take_slot(&mut b, 0);
        frames.push_grown(restore_list_frame(b, 0));
        handoff.push_grown(child);
        return 1;
    }
    let ks = kbox.pop().expect("pop of an empty buffer");
    let mut vs = lbox.pop().expect("pop of an empty buffer");
    let idx = ibox.pop().expect("pop of an empty buffer");
    if ks.is_empty() {
        handoff.push_grown(object_of_parts(ks, vs, idx));
        return 0;
    }
    if frames.len() as u64 >= limit {
        drop_object_buffers(ks, vs);
        return 2;
    }
    let child = take_slot(&mut vs, 0);
    frames.push_grown(restore_obj_frame(ks, vs, idx, 0));
    handoff.push_grown(child);
    1
}

pub(crate) fn drop_opt_value_iter(v: Option<Value>) {
    match v {
        Some(x) => drop_value_iter(x),
        None => {}
    }
}

pub(crate) fn drain_buf_iter(b: &mut Vec<Value>) {
    while !b.is_empty() {
        drop_value_iter(b.pop().expect("pop of an empty buffer"));
    }
}

/// Verifies in O(1) native stack and O(nodes) time that `v` does not nest past `limit` containers,
/// returning `(v, measured_depth_ub)` or dropping `v` iteratively before failing.
pub(crate) fn check_owned_depth_measured(v: Value, limit: u64) -> Result<(Value, u64), Fault> {
    if limit < FAST_WALK_DEPTH {
        let over = has_depth_at_least(&v, limit + 1);
        if over {
            drop_value_iter(v);
            return Err(runtime("Path too deep"));
        }
        return Ok((v, limit));
    }
    let deep = has_depth_at_least(&v, FAST_WALK_DEPTH);
    if !deep {
        return Ok((v, FAST_WALK_DEPTH - 1));
    }
    let mut frames: Vec<RestoreFrame> = Vec::new();
    let mut lbox: Vec<Vec<Value>> = Vec::new();
    let mut kbox: Vec<Vec<Str>> = Vec::new();
    let mut ibox: Vec<Vec<u32>> = Vec::new();
    let mut handoff = Vec::new();
    let mut cur = v;
    let mut max_seen: u64 = FAST_WALK_DEPTH;
    loop {
        let code = step_owned_depth(
            cur,
            limit,
            &mut lbox,
            &mut kbox,
            &mut ibox,
            &mut frames,
            &mut handoff,
        );
        cur = Value::Null;
        if code == 2 {
            drop_restore_frames(frames);
            return Err(runtime("Path too deep"));
        }
        cur = handoff.pop().expect("pop of an empty buffer");
        if code == 1 {
            let d = frames.len() as u64
                + (if let Value::List(items) = &cur
                    && items.is_empty()
                {
                    1
                } else if let Value::Object(JsonObj { keys, .. }) = &cur
                    && keys.is_empty()
                {
                    1
                } else {
                    0
                });
            if d > max_seen {
                max_seen = d;
            }
            continue;
        }
        let leaf_d = frames.len() as u64
            + (if matches!(cur, Value::List(_) | Value::Object(_)) {
                1
            } else {
                0
            });
        if leaf_d > max_seen {
            max_seen = leaf_d;
        }
        let mut stepped = false;
        while !frames.is_empty() {
            let frame = frames.pop().expect("pop of an empty buffer");
            match frame {
                RestoreFrame::List(lf) => {
                    let mut b = lf.items;
                    let at = lf.at;
                    put_slot(&mut b, at, cur);
                    if at + 1 < b.len() as u64 {
                        let next = take_slot(&mut b, at + 1);
                        frames.push_grown(restore_list_frame(b, at + 1));
                        cur = next;
                        stepped = true;
                        break;
                    }
                    cur = list_of(b);
                }
                RestoreFrame::Obj(of) => {
                    let ks = of.keys;
                    let mut b = of.values;
                    let idx = of.index;
                    let at = of.at;
                    put_slot(&mut b, at, cur);
                    if at + 1 < b.len() as u64 {
                        let next = take_slot(&mut b, at + 1);
                        frames.push_grown(restore_obj_frame(ks, b, idx, at + 1));
                        cur = next;
                        stepped = true;
                        break;
                    }
                    cur = object_of_parts(ks, b, idx);
                }
            }
        }
        if !stepped {
            return Ok((cur, if max_seen > limit { limit } else { max_seen }));
        }
    }
}

pub(crate) fn check_owned_depth(v: Value, limit: u64) -> Result<Value, Fault> {
    let (checked, _) = check_owned_depth_measured(v, limit)?;
    Ok(checked)
}

#[inline]
pub(crate) fn observe_value_depth(ast: &mut Ast, v: &Value) {
    if ast.max_depth_ub < MAX_TREE_DEPTH && has_depth_at_least(v, FAST_WALK_DEPTH) {
        ast.max_depth_ub = MAX_TREE_DEPTH;
    }
}

/// Returns the depth contribution of a scalar (`0`) or empty container (`1`), or `.None` for a
/// non-empty container that may hold deeper children.
#[inline]
pub(crate) fn leaf_or_empty_depth(v: &Value) -> Option<u64> {
    match v {
        Value::List(items) => {
            if items.is_empty() {
                Some(1)
            } else {
                None
            }
        }
        Value::Object(JsonObj { keys, .. }) => {
            if keys.is_empty() {
                Some(1)
            } else {
                None
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Str(_) => Some(0),
    }
}

/// Raises `ast.max_depth_ub` for a `setpath(path; leaf)` write whose base and leaf values are
/// already bounded by `ast.max_depth_ub`.
#[inline]
pub(crate) fn observe_setpath_depth(ast: &mut Ast, path: &Value, leaf: &Value) {
    if ast.max_depth_ub >= MAX_TREE_DEPTH {
        return;
    }
    let plen: u64 = match path {
        Value::List(items) => items.len() as u64,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Str(_) | Value::Object(_) => 0,
    };
    if plen == 0 {
        return;
    }
    let leaf_ub = match leaf_or_empty_depth(leaf) {
        Some(d) => d,
        None => {
            if has_depth_at_least(leaf, FAST_WALK_DEPTH) {
                ast.max_depth_ub = MAX_TREE_DEPTH;
                return;
            }
            FAST_WALK_DEPTH - 1
        }
    };
    let ub = plen + leaf_ub;
    if ub > ast.max_depth_ub {
        ast.max_depth_ub = if ub > MAX_TREE_DEPTH {
            MAX_TREE_DEPTH
        } else {
            ub
        };
    }
}

pub(crate) fn check_owned_depth_tracked(
    ast: &mut Ast,
    v: Value,
    limit: u64,
) -> Result<Value, Fault> {
    let (checked, d) = check_owned_depth_measured(v, limit)?;
    if d > ast.max_depth_ub {
        ast.max_depth_ub = d;
    }
    Ok(checked)
}

pub(crate) fn check_buf_depths_tracked(
    ast: &mut Ast,
    b: &mut Vec<Value>,
    start: u64,
    limit: u64,
) -> Result<(), Fault> {
    let mut i = start;
    while i < b.len() as u64 {
        let v = take_slot(b, i);
        let ok = match check_owned_depth_tracked(ast, v, limit) {
            Ok(v) => v,
            Err(err) => {
                drain_buf_iter(b);
                return Err(err);
            }
        };
        put_slot(b, i, ok);
        i += 1;
    }
    Ok(())
}

#[inline]
pub(crate) fn guard_container_depth(ast: &mut Ast, v: Value, delta: u64) -> Result<Value, Fault> {
    if !has_depth_at_least(&v, FAST_WALK_DEPTH) {
        return Ok(v);
    }
    if ast.max_depth_ub + delta <= MAX_TREE_DEPTH {
        ast.max_depth_ub += delta;
        return Ok(v);
    }
    check_owned_depth_tracked(ast, v, MAX_TREE_DEPTH)
}

/// Enforces `MAX_TREE_DEPTH` at construction time before grafting `rep` inside `steps_len`
/// enclosing containers, updating `ast.max_depth_ub` conservatively with `steps_len + depth(rep)`.
pub(crate) fn graft_depth_guard(ast: &mut Ast, rep: Value, steps_len: u64) -> Result<Value, Fault> {
    if steps_len == 0 && ast.max_depth_ub <= MAX_TREE_DEPTH {
        return Ok(rep);
    }
    if steps_len > MAX_TREE_DEPTH {
        drop_value_iter(rep);
        return Err(runtime("Path too deep"));
    }
    if let Some(add) = leaf_or_empty_depth(&rep) {
        let ub = if steps_len + add > MAX_TREE_DEPTH {
            MAX_TREE_DEPTH
        } else {
            steps_len + add
        };
        if ub > ast.max_depth_ub {
            ast.max_depth_ub = ub;
        }
        return Ok(rep);
    }
    let rem = MAX_TREE_DEPTH - steps_len;
    if rem < FAST_WALK_DEPTH {
        let (cv, d) = check_owned_depth_measured(rep, rem)?;
        if steps_len + d > ast.max_depth_ub {
            ast.max_depth_ub = steps_len + d;
        }
        return Ok(cv);
    }
    if !has_depth_at_least(&rep, FAST_WALK_DEPTH) {
        let ub = steps_len + FAST_WALK_DEPTH - 1;
        if ub > ast.max_depth_ub {
            ast.max_depth_ub = ub;
        }
        return Ok(rep);
    }
    if ast.max_depth_ub + steps_len <= MAX_TREE_DEPTH {
        ast.max_depth_ub += steps_len;
        return Ok(rep);
    }
    let (cv, d) = check_owned_depth_measured(rep, rem)?;
    if steps_len + d > ast.max_depth_ub {
        ast.max_depth_ub = steps_len + d;
    }
    Ok(cv)
}

#[inline]
pub(crate) fn guard_buf_depths(ast: &mut Ast, b: &mut Vec<Value>, start: u64) -> Result<(), Fault> {
    if ast.max_depth_ub < MAX_TREE_DEPTH {
        return Ok(());
    }
    let mut i = start;
    while i < b.len() as u64 {
        if has_depth_at_least(&b[i as usize], FAST_WALK_DEPTH) {
            let v = take_slot(b, i);
            let ok = match check_owned_depth_tracked(ast, v, MAX_TREE_DEPTH) {
                Ok(v) => v,
                Err(err) => {
                    drain_buf_iter(b);
                    return Err(err);
                }
            };
            put_slot(b, i, ok);
        }
        i += 1;
    }
    Ok(())
}
