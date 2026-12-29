use std.collections.{StrMap, Dict}

// Scalar slots and the values of every array share a Dict. The array prefix
// cannot collide with an AWK identifier. These links keep iteration independent
// of hash order and avoid scanning unrelated arrays after every split().
pub struct ArrayIndex {
    pub first: StrMap,
    pub last: StrMap,
    pub live: StrMap,
    pub keys: StrVec,
    pub next: Vec[i64]
}

pub fn new_index() -> ArrayIndex {
    ArrayIndex { first: StrMap.new(), last: StrMap.new(), live: StrMap.new(), keys: StrVec.new(), next: Vec.new() }
}

// Slots are append-only. A loop takes the initial high-water mark; a key
// deleted and inserted again cannot resurface in that loop, even if the
// nested statement rehashes the Dict or clears the entire array.
pub fn link_key(mut index: ArrayIndex, a: str, k: str) {
    let id = index.keys.len()
    let prev = index.last.get_or(a, -1)
    if prev < 0 { index.first.insert(a, id) } else { index.next[prev] = id }
    index.keys.push(k)
    index.next.push(-1)
    index.last.insert(a, id)
    index.live.insert(k, id)
}

pub fn clear_keys(mut index: ArrayIndex, mut values: Dict, a: str) {
    var j = index.first.get_or(a, -1)
    while j >= 0 {
        let k = index.keys.get(j)
        values.remove(k)
        index.live.remove(k)
        j = index.next[j]
    }
    index.first.remove(a)
    index.last.remove(a)
}
