//! `apps/bjq/value/object.blood`.
use crate::*;

/// Below this many members an `ObjAccum` scans `keys` linearly with zero map allocation; at it,
/// `index` is built once so large object constructors, merges, and `from_entries` stay O(N).
pub(crate) const OBJ_MAP_THRESHOLD: u64 = 16;

/// Order-preserving JSON object builder with O(1) amortized in-place key replacement.
#[derive(Debug)]
pub struct ObjAccum {
    pub keys: Vec<Str>,
    pub values: Vec<Value>,
    pub index: Vec<u32>,
}

impl ObjAccum {
    pub fn new() -> ObjAccum {
        ObjAccum {
            keys: Vec::new(),
            values: Vec::new(),
            index: Vec::new(),
        }
    }
}

impl ObjAccum {
    /// Moves an owned `JsonObj` into an `ObjAccum` in O(1), reusing its `index` when present and
    /// promoting once if a medium decoded object (`16..255` keys) enters its first mutation.
    pub fn from_json_obj(obj: JsonObj) -> ObjAccum {
        let ks = obj.keys;
        let vs = obj.values;
        let idx = obj.index;
        let want = obj_index_cap(ks.len() as u64);
        let ready = if want == 0 || idx.len() as u64 == want {
            idx
        } else {
            build_obj_index(&ks)
        };
        ObjAccum {
            keys: ks,
            values: vs,
            index: ready,
        }
    }
}

pub(crate) fn take_object_accum(mut v: Value) -> ObjAccum {
    match &mut v {
        Value::Object(obj) => {
            let obj = rt::deep::take(obj);
            ObjAccum::from_json_obj(obj)
        }
        Value::List(items) => {
            let items = rt::deep::take(items);
            let mut b = items;
            drain_buf_iter(&mut b);
            ObjAccum::new()
        }
        Value::Null | Value::Bool(..) | Value::Number(..) | Value::Str(..) => ObjAccum::new(),
    }
}

impl ObjAccum {
    pub fn rebuild_index(&mut self) {
        self.index = if self.keys.len() as u64 >= OBJ_MAP_THRESHOLD {
            build_obj_index(&self.keys)
        } else {
            Vec::new()
        };
    }
}

impl ObjAccum {
    pub fn from_value(v: &Value) -> ObjAccum {
        let mut acc: ObjAccum = ObjAccum::new();
        match v {
            Value::Object(JsonObj { keys, values, .. }) => {
                buf_reserve(&mut acc.keys, keys.len() as u64);
                buf_reserve(&mut acc.values, values.len() as u64);
                for i in 0..keys.len() as u64 {
                    acc.set(&keys[i as usize], clone_value(&values[i as usize]));
                }
            }
            _ => {}
        }
        acc
    }
}

impl ObjAccum {
    /// Sets `key` only when it is absent, so a repeated `--arg x 1 --arg x 2` keeps the first,
    /// the way `$x` does.
    pub fn set_first(&mut self, key: &str, value: Value) {
        match self.find_pos(key) {
            Some(..) => drop_value_iter(value),
            None => self.push_unique(key, value),
        }
    }
}

impl ObjAccum {
    pub fn find_pos(&self, key: &str) -> Option<u64> {
        obj_parts_find_idx(&self.keys, &self.index, key)
    }
}

impl ObjAccum {
    pub fn push_unique_owned(&mut self, key: Str, value: Value) {
        let pos: u64 = self.keys.len() as u64;
        self.keys.push_grown(key);
        self.values.push_grown(value);
        let want: u64 = obj_index_cap(self.keys.len() as u64);
        if want == 0 {
            return;
        }
        if self.index.len() as u64 != want {
            self.index = build_obj_index(&self.keys);
        } else {
            obj_index_put(&self.keys, &mut self.index, &self.keys[pos as usize], pos);
        }
    }
}

impl ObjAccum {
    pub fn push_unique(&mut self, key: &str, value: Value) {
        self.push_unique_owned(rt::owned(&key), value);
    }
}

impl ObjAccum {
    pub fn set(&mut self, key: &str, value: Value) {
        match self.find_pos(key) {
            Some(pos) => self.values[pos as usize] = value,
            None => self.push_unique(key, value),
        }
    }
}

impl ObjAccum {
    pub fn into_value(self) -> Value {
        let ks = self.keys;
        let vs = self.values;
        let idx = self.index;
        let want = obj_index_cap(ks.len() as u64);
        let ready: Vec<u32> = if want == 0 {
            Vec::new()
        } else if idx.len() as u64 == want {
            idx
        } else {
            build_obj_index(&ks)
        };
        Value::Object(JsonObj {
            keys: ks,
            values: vs,
            index: ready,
        })
    }
}

/// Both JSON readers finish their children before closing an object. Collapse
/// only this level: keep each key in its first slot and swap its last value
/// into that slot. The tail owns any displaced subtrees until iterative drop.
pub(crate) fn decoded_object(mut keys: Vec<Str>, mut values: Vec<Value>) -> Value {
    let n = keys.len() as u64;
    if n < 2 {
        return object_of(keys, values);
    }
    let mut index: Vec<u32> = vec![0; obj_index_cap(n) as usize];
    let mut kept = 0u64;
    for i in 0..n {
        let found = if index.is_empty() {
            object_find_before(&keys, &keys[i as usize], kept)
        } else {
            obj_parts_find_idx(&keys, &index, &keys[i as usize])
        };
        if let Some(pos) = found {
            values.swap(pos as usize, i as usize);
        } else {
            if kept != i {
                keys.swap(kept as usize, i as usize);
                values.swap(kept as usize, i as usize);
            }
            if !index.is_empty() {
                obj_index_put(&keys, &mut index, &keys[kept as usize], kept);
            }
            kept += 1;
        }
    }
    if kept < n {
        keys.truncate(kept as usize);
        while values.len() as u64 > kept {
            drop_value_iter(values.pop().expect("pop of an empty buffer"));
        }
    }
    if kept >= DECODE_INDEX_THRESHOLD && index.len() as u64 == obj_index_cap(kept) {
        return object_of_parts(keys, values, index);
    }
    object_of(keys, values)
}
