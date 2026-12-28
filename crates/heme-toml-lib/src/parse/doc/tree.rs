//! `pkg/toml/parse/doc/tree.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn node_field_count(node: &Node) -> u64 {
    if node.pool_len > 0 {
        node.pool_len
    } else {
        node.fields.len() as u64
    }
}

#[inline(always)]
pub(crate) fn node_field(node: &Node, pool: &[Field], i: u64) -> Field {
    if node.pool_len > 0 {
        pool[node.pool_start.wrapping_add(i) as usize]
    } else {
        node.fields[i as usize]
    }
}

#[cold]
pub(crate) fn unpack_node_fields(d: &mut Doc, raw: u64, extra: u64) {
    let (pstart, plen): (u64, u64) = (
        d.nodes[raw as usize].pool_start,
        d.nodes[raw as usize].pool_len,
    );
    if plen == 0 {
        return;
    }
    let mut fs: Vec<Field> = Vec::with_capacity(plen.wrapping_add(extra) as usize);
    for i in 0u64..plen {
        fs.push_grown(d.field_pool[pstart.wrapping_add(i) as usize]);
    }
    d.nodes[raw as usize].fields = fs;
    d.nodes[raw as usize].fields_private = true;
    d.nodes[raw as usize].pool_len = 0;
    d.nodes[raw as usize].pool_start = 0;
    if pstart.wrapping_add(plen) == d.field_pool.len() as u64 {
        d.field_pool.truncate(pstart as usize);
    }
}

pub fn doc_with_hint(src_len: u64, focus: Focus, hit_focus: Focus) -> Doc {
    let cap: u64 = if src_len == 0 {
        1
    } else if matches!(focus, Focus::Keep) {
        (src_len >> 7) + 1
    } else {
        16
    };
    let mut nodes: Vec<Node> = Vec::with_capacity(cap as usize);
    nodes.push_grown(Node {
        focus,
        definition: Definition::Implicit,
        has_open: false,
        fields_private: false,
        open_count: 0,
        fields: Vec::new(),
        pool_start: 0,
        pool_len: 0,
        hashes: Vec::new(),
        body: Bytes::new(),
        body_start: 0,
        body_len: 0,
        slots: Vec::new(),
    });
    let keep_pool: bool = matches!(focus, Focus::Keep) && src_len > 0;
    let field_pool: Vec<Field> = if keep_pool {
        Vec::with_capacity(((src_len >> 5) + 16) as usize)
    } else {
        Vec::new()
    };
    Doc {
        nodes,
        field_pool,
        field_pool_reserved: keep_pool,
        hit_focus,
        src_len,
        arrays: Vec::new(),
        body_pool: Bytes::new(),
        decoded: Vec::new(),
        values: Vec::new(),
        free_decoded: Vec::new(),
        free_values: Vec::new(),
        free_nodes: Vec::new(),
        free_arrays: Vec::new(),
        header_node: ROOT,
        header_depth: 0,
        dot_sec: u64::MAX,
        dot_from: 0,
        dot_len: 0,
        dot_node: 0,
        dot_depth: 0,
        hdr_from: 0,
        hdr_len: 0,
        hdr_node: 0,
        hdr_depth: 0,
        hdr_pfrom: 0,
        hdr_plen: 0,
        hdr_pnode: 0,
        hdr_pdepth: 0,
        tagged: false,
        selected: None,
        selected_json: Bytes::new(),
    }
}

/// True only when the document root parses in JSON projection mode, which is the sole mode
/// that shares the JSON-only `Doc.body_pool` and JSON `Doc.field_pool` paths. Root `.Keep`
/// still shares `Doc.field_pool` through `doc_with_hint` and `flush_keep_buf` without matching
/// this predicate, and `Skip` and `Seek` leave both pools unused.
#[inline(always)]
pub fn doc_json_pools_on(d: &Doc) -> bool {
    matches!(d.nodes[ROOT.raw as usize].focus, Focus::Json)
}

#[inline(always)]
pub fn node_body_len(d: &Doc, raw: u64) -> u64 {
    if d.nodes[raw as usize].body_len > 0 {
        d.nodes[raw as usize].body_len
    } else {
        d.nodes[raw as usize].body.len() as u64
    }
}

#[inline]
pub fn node_body_view(d: &Doc, raw: u64) -> &[u8] {
    if d.nodes[raw as usize].body_len > 0 {
        let start: u64 = d.nodes[raw as usize].body_start;
        let blen: u64 = d.nodes[raw as usize].body_len;
        &(&d.body_pool)[start as usize..(start + blen) as usize]
    } else {
        &d.nodes[raw as usize].body
    }
}

pub fn ensure_body_pool(d: &mut Doc) {
    if !doc_json_pools_on(d) {
        return;
    }
    if d.body_pool.capacity() == 0 {
        bytes_reserve(&mut d.body_pool, 64);
    }
}

pub fn ensure_body_pool_full(d: &mut Doc) {
    if !doc_json_pools_on(d) || d.src_len == 0 {
        ensure_body_pool(d);
        return;
    }
    let want: u64 = d.src_len * (if d.tagged { 3 } else { 1 }) + 64;
    if (d.body_pool.capacity() as u64) < want {
        let mut fresh: Bytes = Bytes::with_capacity(want as usize);
        rt::push_bytes(&mut fresh, &d.body_pool);
        let _ = std::mem::replace(&mut d.body_pool, fresh);
    }
}

/// Grows the detached `Doc.body_pool`. `allow_full` is false while a root body is still a
/// small local prefix (a clean top-level `[[package]]` stream never pays `src_len` on the root);
/// private promoted buffers never call this at all.
pub fn ensure_body_cap(body: &mut Bytes, d: &Doc, allow_full: bool, extra: u64) {
    if !doc_json_pools_on(d) {
        return;
    }
    if !allow_full {
        if body.capacity() == 0 {
            bytes_reserve(body, if extra > 256 { extra } else { 256 });
        }
        return;
    }
    let base: u64 = if d.src_len > 0 {
        d.src_len * (if d.tagged { 3 } else { 1 }) + 64
    } else {
        256
    };
    let want: u64 = if base > extra { base } else { extra };
    if base <= 4096 {
        if body.capacity() == 0 {
            bytes_reserve(body, want);
        }
        return;
    }
    if (body.capacity() as u64) < want {
        let mut fresh: Bytes = Bytes::with_capacity(want as usize);
        rt::push_bytes(&mut fresh, body);
        *body = fresh;
    }
}

/// Reserves the shared field pool once. `want` is the JSON src-sized target or a 32-field
/// baseline; `need` still acts as a lower bound when larger. In practice every caller arrives
/// through `can_pool_field` (`count < SMALL_TABLE_LIMIT`), so `want` is normally the binding target.
pub fn reserve_field_pool(d: &mut Doc, need: u64) {
    if d.field_pool_reserved {
        return;
    }
    let want: u64 = if doc_json_pools_on(d) && d.src_len > 0 {
        (d.src_len >> 5) + 16
    } else {
        32
    };
    buf_reserve(&mut d.field_pool, if want > need { want } else { need });
    d.field_pool_reserved = true;
}

#[inline]
pub fn can_pool_field(d: &Doc, raw: u64, count: u64) -> bool {
    if raw == ROOT.raw
        || !matches!(d.nodes[raw as usize].focus, Focus::Json)
        || count >= SMALL_TABLE_LIMIT
        || !doc_json_pools_on(d)
    {
        return false;
    }
    let plen: u64 = d.nodes[raw as usize].pool_len;
    if plen > 0 {
        return d.nodes[raw as usize].slots.is_empty()
            && d.nodes[raw as usize].pool_start + plen == d.field_pool.len() as u64;
    }
    d.nodes[raw as usize].fields.is_empty()
        && !d.nodes[raw as usize].fields_private
        && d.nodes[raw as usize].slots.is_empty()
}

pub fn pool_field_push(d: &mut Doc, raw: u64, f: Field, count: u64) {
    if d.nodes[raw as usize].pool_len == 0 {
        reserve_field_pool(d, count);
        d.nodes[raw as usize].pool_start = d.field_pool.len() as u64;
    }
    d.field_pool.push_grown(f);
    d.nodes[raw as usize].pool_len += 1;
}

/// Batch-pools the active-leaf stack fields into a fresh (`pool_len == 0`) JSON node.
/// Returns false when the node cannot use the pool; the caller then builds a private vector.
#[inline]
pub fn pool_fields_batch(
    d: &mut Doc,
    raw: u64,
    count: u64,
    starts: [u64; 32],
    lens: [u64; 32],
    shapes: [u8; 32],
    end_off: u64,
) -> bool {
    if d.nodes[raw as usize].pool_len != 0 || !can_pool_field(d, raw, count) {
        return false;
    }
    for j in 0..count {
        let tag: u64 = if shapes[j as usize] == 0 {
            TAG_SEALED_SCALAR
        } else {
            TAG_SEALED_COMPOSITE
        };
        pool_field_push(
            d,
            raw,
            Field {
                from: starts[j as usize],
                to: (starts[j as usize] + lens[j as usize]) | KEY_JSON_SAFE,
                payload: 0,
                end_tag: end_off | tag,
            },
            count,
        );
    }
    true
}

/// Makes a node's body ready for append. Returns true when the body lives in
/// `Doc.body_pool` at its tail (updates use `node_body_commit`), false when it lives in
/// `node.body`. A pooled non-tail body is promoted once into `node.body` (strictly O(n)).
pub fn node_body_begin(d: &mut Doc, raw: u64) -> bool {
    if !doc_json_pools_on(d) {
        return false;
    }
    let blen: u64 = d.nodes[raw as usize].body_len;
    if blen > 0 {
        let start: u64 = d.nodes[raw as usize].body_start;
        if start + blen == d.body_pool.len() as u64 {
            return true;
        }
        let src = &(&d.body_pool)[start as usize..(start + blen) as usize];
        d.nodes[raw as usize].body.clear();
        rt::push_bytes(&mut d.nodes[raw as usize].body, src);
        d.nodes[raw as usize].body_len = 0;
        d.nodes[raw as usize].body_start = 0;
        return false;
    }
    if !d.nodes[raw as usize].body.is_empty() {
        return false;
    }
    ensure_body_pool(d);
    d.nodes[raw as usize].body_start = d.body_pool.len() as u64;
    d.nodes[raw as usize].body_len = 0;
    true
}

#[inline(always)]
pub fn node_body_commit(d: &mut Doc, raw: u64, in_pool: bool) {
    if in_pool {
        let blen: u64 = d.body_pool.len() as u64 - d.nodes[raw as usize].body_start;
        if blen > 0 {
            d.nodes[raw as usize].body_len = blen;
        } else {
            d.nodes[raw as usize].body_len = 0;
            d.nodes[raw as usize].body_start = 0;
        }
    }
}

pub fn node_append_bytes(d: &mut Doc, raw: u64, xs: &[u8]) {
    if xs.is_empty() {
        return;
    }
    if node_body_begin(d, raw) {
        rt::push_bytes(&mut d.body_pool, xs);
        node_body_commit(d, raw, true);
    } else {
        rt::push_bytes(&mut d.nodes[raw as usize].body, xs);
    }
}

/// Transfers a node's body into `body` for `AMODE_JSON_NODE` buffering. Returns
/// `(in_pool, start)`: when `in_pool`, `body` holds the detached `Doc.body_pool` and the
/// node owns `body[start..]`; otherwise `body` holds the node's own `body`.
pub fn active_body_begin(d: &mut Doc, raw: u64, body: &mut Bytes) -> (bool, u64) {
    if !doc_json_pools_on(d) {
        *body = std::mem::replace(&mut d.nodes[raw as usize].body, Bytes::new());
        return (false, 0);
    }
    let blen: u64 = d.nodes[raw as usize].body_len;
    if blen > 0 {
        let start: u64 = d.nodes[raw as usize].body_start;
        if start + blen == d.body_pool.len() as u64 {
            d.nodes[raw as usize].body_len = 0;
            d.nodes[raw as usize].body_start = 0;
            *body = std::mem::replace(&mut d.body_pool, Bytes::new());
            return (true, start);
        }
        let src = &(&d.body_pool)[start as usize..(start + blen) as usize];
        body.clear();
        rt::push_bytes(body, src);
        d.nodes[raw as usize].body_len = 0;
        d.nodes[raw as usize].body_start = 0;
        return (false, 0);
    }
    if !d.nodes[raw as usize].body.is_empty() {
        *body = std::mem::replace(&mut d.nodes[raw as usize].body, Bytes::new());
        return (false, 0);
    }
    let start: u64 = d.body_pool.len() as u64;
    *body = std::mem::replace(&mut d.body_pool, Bytes::new());
    (true, start)
}

pub fn active_body_commit(d: &mut Doc, raw: u64, in_pool: bool, start: u64, body: &mut Bytes) {
    if in_pool {
        let alen: u64 = body.len() as u64 - start;
        if alen > 0 {
            d.nodes[raw as usize].body_start = start;
            d.nodes[raw as usize].body_len = alen;
        } else {
            d.nodes[raw as usize].body_start = 0;
            d.nodes[raw as usize].body_len = 0;
        }
        let pool_now: Bytes = std::mem::replace(body, Bytes::new());
        let _ = std::mem::replace(&mut d.body_pool, pool_now);
    } else {
        d.nodes[raw as usize].body = std::mem::replace(body, Bytes::new());
        d.nodes[raw as usize].body_start = 0;
        d.nodes[raw as usize].body_len = 0;
    }
}

#[cold]
pub(crate) fn doc_reuse_value(d: &mut Doc, val: Value) -> u64 {
    let idx: u64 = d.free_values.pop().ok_or(NotFound {}).unwrap_or(0);
    let _ = std::mem::replace(&mut d.values[idx as usize], val);
    idx
}

#[inline]
pub fn doc_push_value(d: &mut Doc, val: Value) -> u64 {
    if !d.free_values.is_empty() {
        return doc_reuse_value(d, val);
    }
    let idx: u64 = d.values.len() as u64;
    d.values.push_grown(val);
    idx
}

pub fn doc_free_value(d: &mut Doc, idx: u64) {
    let _ = std::mem::replace(&mut d.values[idx as usize], Value::Bool(false));
    d.free_values.push_grown(idx);
}

pub fn decoded_push(decoded: &mut Vec<Str>, free: &mut Vec<u64>, text: Str) -> u64 {
    if !free.is_empty() {
        let idx: u64 = free.pop().ok_or(NotFound {}).unwrap_or(0);
        let _ = std::mem::replace(&mut decoded[idx as usize], text);
        return idx;
    }
    let idx: u64 = decoded.len() as u64;
    decoded.push_grown(text);
    idx
}

#[inline]
pub fn doc_free_decoded(d: &mut Doc, idx: u64) {
    let _ = std::mem::replace(&mut d.decoded[idx as usize], Str::new());
    d.free_decoded.push_grown(idx);
}

#[inline]
pub fn doc_release_key(d: &mut Doc, key: KeyRef) {
    if key_is_decoded(key) {
        doc_free_decoded(d, key.from);
    }
}

pub fn new_table(d: &mut Doc, definition: Definition, focus: Focus) -> NodeId {
    if !d.free_nodes.is_empty() {
        let raw: u64 = d.free_nodes.pop().ok_or(NotFound {}).unwrap_or(0);
        d.nodes[raw as usize].definition = definition;
        d.nodes[raw as usize].focus = focus;
        d.nodes[raw as usize].pool_start = 0;
        d.nodes[raw as usize].pool_len = 0;
        d.nodes[raw as usize].body_start = 0;
        d.nodes[raw as usize].body_len = 0;
        return NodeId { raw };
    }
    let id = NodeId {
        raw: d.nodes.len() as u64,
    };
    d.nodes.push_grown(Node {
        definition,
        focus,
        has_open: false,
        fields_private: false,
        open_count: 0,
        fields: Vec::new(),
        pool_start: 0,
        pool_len: 0,
        hashes: Vec::new(),
        body: Bytes::new(),
        body_start: 0,
        body_len: 0,
        slots: Vec::new(),
    });
    id
}

pub fn new_array(d: &mut Doc, focus: Focus, first: NodeId) -> ArrayId {
    if !d.free_arrays.is_empty() {
        let raw: u64 = d.free_arrays.pop().ok_or(NotFound {}).unwrap_or(0);
        d.arrays[raw as usize].focus = focus;
        d.arrays[raw as usize].items.push_grown(first);
        d.arrays[raw as usize].count = 1;
        return ArrayId { raw };
    }
    let id = ArrayId {
        raw: d.arrays.len() as u64,
    };
    let mut items: Vec<NodeId> = Vec::with_capacity(2);
    items.push_grown(first);
    d.arrays.push_grown(TableArray {
        focus,
        items,
        count: 1,
    });
    id
}

pub fn release_node_storage(d: &mut Doc, nid: NodeId, clear_body: bool) {
    let has_open: bool = d.nodes[nid.raw as usize].has_open;
    let flen: u64 = node_field_count(&d.nodes[nid.raw as usize]);
    let mut i: u64 = flen;
    while i > 0 {
        i -= 1;
        let f: Field = node_field(&d.nodes[nid.raw as usize], &d.field_pool, i);
        if key_is_decoded(field_key(f)) {
            doc_free_decoded(d, f.from);
        }
        let tag: u64 = field_tag(f);
        if tag == TAG_CLOSED_SCALAR || tag == TAG_CLOSED_COMPOSITE {
            doc_free_value(d, f.payload);
        } else if has_open && tag == TAG_TABLE {
            let child = NodeId { raw: f.payload };
            release_node_storage(d, child, true);
            d.free_nodes.push_grown(child.raw);
        } else if has_open && tag == TAG_ARRAY {
            let aid: u64 = f.payload;
            let alen: u64 = d.arrays[aid as usize].items.len() as u64;
            let mut j: u64 = alen;
            while j > 0 {
                j -= 1;
                let item: NodeId = d.arrays[aid as usize].items[j as usize];
                release_node_storage(d, item, true);
                d.free_nodes.push_grown(item.raw);
            }
            d.arrays[aid as usize].items.clear();
            d.free_arrays.push_grown(aid);
        }
    }
    if !d.nodes[nid.raw as usize].fields.is_empty() {
        d.nodes[nid.raw as usize].fields.clear();
        d.nodes[nid.raw as usize].fields_private = true;
    }
    let plen: u64 = d.nodes[nid.raw as usize].pool_len;
    if plen > 0 {
        let pstart: u64 = d.nodes[nid.raw as usize].pool_start;
        d.nodes[nid.raw as usize].pool_len = 0;
        d.nodes[nid.raw as usize].pool_start = 0;
        if pstart + plen == d.field_pool.len() as u64 {
            d.field_pool.truncate(pstart as usize);
        }
    }
    if !d.nodes[nid.raw as usize].hashes.is_empty() {
        d.nodes[nid.raw as usize].hashes.clear();
    }
    if !d.nodes[nid.raw as usize].slots.is_empty() {
        d.nodes[nid.raw as usize].slots = Vec::new();
    }
    if clear_body {
        if !d.nodes[nid.raw as usize].body.is_empty() {
            d.nodes[nid.raw as usize].body.clear();
        }
        let blen: u64 = d.nodes[nid.raw as usize].body_len;
        if blen > 0 {
            let bstart: u64 = d.nodes[nid.raw as usize].body_start;
            d.nodes[nid.raw as usize].body_len = 0;
            d.nodes[nid.raw as usize].body_start = 0;
            if bstart + blen == d.body_pool.len() as u64 {
                d.body_pool.truncate(bstart as usize);
            }
        }
    }
    d.nodes[nid.raw as usize].has_open = false;
    d.nodes[nid.raw as usize].open_count = 0;
    d.dot_len = 0;
    d.hdr_len = 0;
    d.hdr_plen = 0;
}

#[inline]
pub fn next_segment(i: u64, segs: &[SeekSeg], hit: Focus) -> Focus {
    if i + 1 == segs.len() as u64 {
        hit
    } else {
        Focus::Seek(i + 1)
    }
}

#[inline(always)]
pub fn key_focus(
    parent: Focus,
    segs: &[SeekSeg],
    key: KeyRef,
    s: &[u8],
    decoded: &[Str],
    hit: Focus,
) -> Focus {
    let Focus::Seek(i) = parent else {
        return parent;
    };
    let SeekSeg::Key { name, .. } = &segs[i as usize] else {
        return Focus::Skip;
    };
    if key_bytes_eq(key, s, decoded, name.as_bytes()) {
        next_segment(i, segs, hit)
    } else {
        Focus::Skip
    }
}

#[inline]
pub fn item_focus(parent: Focus, segs: &[SeekSeg], index: u64, hit: Focus) -> Focus {
    let Focus::Seek(i) = parent else {
        return parent;
    };
    let target: i64 = match &segs[i as usize] {
        SeekSeg::Key { index: idx, .. } => *idx,
        SeekSeg::Index(idx) => {
            if *idx == -1 {
                return next_segment(i, segs, hit);
            }
            *idx
        }
    };
    if target >= 0 && target as u64 == index {
        next_segment(i, segs, hit)
    } else {
        Focus::Skip
    }
}

#[inline(always)]
pub fn array_seek_target(parent: Focus, segs: &[SeekSeg]) -> i64 {
    let Focus::Seek(i) = parent else {
        return -2;
    };
    match &segs[i as usize] {
        SeekSeg::Key { index: idx, .. } => {
            if *idx >= 0 {
                *idx
            } else {
                -2
            }
        }
        SeekSeg::Index(idx) => {
            if *idx >= -1 {
                *idx
            } else {
                -2
            }
        }
    }
}

#[inline(always)]
pub fn is_tail_one(parent: Focus, segs: &[SeekSeg]) -> bool {
    (if let Focus::Seek(i) = parent
        && let SeekSeg::Index(index) = &segs[i as usize]
        && *index == -1
    {
        true
    } else {
        false
    })
}

#[inline]
pub fn select_child(d: &mut Doc, parent: Focus, focus: Focus, child: Child) {
    if matches!(parent, Focus::Seek(..)) && matches!(focus, Focus::Keep | Focus::Json) {
        d.selected = Some(Selected::Open(child));
    }
}

#[inline(always)]
pub(crate) fn field_lookup_slice(fs: &[Field], s: &[u8], decoded: &[Str], key: KeyRef) -> u64 {
    let flen: u64 = fs.len() as u64;
    if (key.to & KEY_DECODED) == 0 {
        let kb = &s[key.from as usize..(key.to & KEY_END_MASK) as usize];
        let klen: u64 = kb.len() as u64;
        for i in 0..flen {
            let fto: u64 = fs[i as usize].to;
            let ffrom: u64 = fs[i as usize].from;
            if (fto & KEY_DECODED) == 0 {
                let fend: u64 = fto & KEY_END_MASK;
                if fend.wrapping_sub(ffrom) == klen
                    && (klen == 0
                        || (s[fend.wrapping_sub(1) as usize] == kb[klen.wrapping_sub(1) as usize]
                            && (klen == 1
                                || bytes_eq_short(&s[ffrom as usize..fend as usize], kb))))
                {
                    return i.wrapping_add(1);
                }
            } else if bytes_eq_short(decoded[ffrom as usize].as_bytes(), kb) {
                return i.wrapping_add(1);
            }
        }
    } else {
        for i in 0..flen {
            if key_same(field_key(fs[i as usize]), key, s, decoded) {
                return i.wrapping_add(1);
            }
        }
    }
    0
}

#[inline]
pub(crate) fn field_lookup_doc(
    node: &Node,
    pool: &[Field],
    s: &[u8],
    decoded: &[Str],
    key: KeyRef,
    out_hash: &mut u64,
    out_slot: &mut u64,
) -> u64 {
    if node.pool_len > 0 {
        return field_lookup_slice(
            &pool[node.pool_start as usize..node.pool_start.wrapping_add(node.pool_len) as usize],
            s,
            decoded,
            key,
        );
    }
    field_lookup_hashed(node, s, decoded, key, out_hash, out_slot)
}

/// Large tables use a private open-addressed index (`0` = empty, `idx + 1` = slot).
#[inline]
pub fn field_lookup_hashed(
    node: &Node,
    s: &[u8],
    decoded: &[Str],
    key: KeyRef,
    out_hash: &mut u64,
    out_slot: &mut u64,
) -> u64 {
    let slen: u64 = node.slots.len() as u64;
    if slen == 0 {
        return field_lookup_slice(&node.fields, s, decoded, key);
    } else {
        let h: u64 = key_hash(key, s, decoded);
        *out_hash = h;
        let mask: u64 = slen.wrapping_sub(1);
        let mut slot: u64 = h & mask;
        loop {
            let entry: u64 = node.slots[slot as usize];
            if entry == 0 {
                *out_slot = slot;
                break;
            }
            if node.hashes[entry.wrapping_sub(1) as usize] == h
                && key_same(
                    field_key(node.fields[entry.wrapping_sub(1) as usize]),
                    key,
                    s,
                    decoded,
                )
            {
                return entry;
            }
            slot = slot.wrapping_add(1) & mask;
        }
    }
    0
}

#[inline]
pub fn index_field_hash(slots: &mut Vec<u64>, idx: u64, hash: u64) {
    let mask: u64 = (slots.len() as u64).wrapping_sub(1);
    let mut slot: u64 = hash & mask;
    while slots[slot as usize] != 0 {
        slot = slot.wrapping_add(1) & mask;
    }
    slots[slot as usize] = idx.wrapping_add(1);
}

#[inline(always)]
pub fn push_slice_fast(out: &mut Bytes, s: &[u8], from: u64, len: u64) {
    if len == 0 {
        return;
    }
    rt::push_bytes(out, &s[from as usize..from.wrapping_add(len) as usize]);
}

#[inline(always)]
pub fn emit_safe_key(out: &mut Bytes, comma: bool, s: &[u8], kf: u64, kt: u64) {
    let _ = write_spare(out, (kt - kf) + 4, |w: &mut SpareWriter| {
        if comma {
            w.push(b',');
        }
        w.push(b'"');
        w.push_bytes(&s[kf as usize..kt as usize]);
        w.push(b'"');
        w.push(b':');
    });
}

#[inline(always)]
pub fn emit_kv_safe_raw(
    out: &mut Bytes,
    comma: bool,
    s: &[u8],
    kf: u64,
    kt: u64,
    vf: u64,
    vt: u64,
) {
    let _ = write_spare(out, (kt - kf) + (vt - vf) + 4, |w: &mut SpareWriter| {
        if comma {
            w.push(b',');
        }
        w.push(b'"');
        w.push_bytes(&s[kf as usize..kt as usize]);
        w.push(b'"');
        w.push(b':');
        w.push_bytes(&s[vf as usize..vt as usize]);
    });
}

#[inline(always)]
pub fn emit_obj_sep(out: &mut Bytes) {
    rt::push_bytes(out, b"},{");
}

#[inline]
pub fn write_key_into(out: &mut Bytes, comma: bool, s: &[u8], decoded: &[Str], key: KeyRef) {
    if key_is_safe(key) {
        emit_safe_key(out, comma, s, key.from, key_end(key));
        return;
    }
    if comma {
        rt::push_byte(out, b',');
    }
    if !key_is_decoded(key) {
        rt::json::push_str_bytes(out, &s[key.from as usize..key_end(key) as usize]);
    } else {
        write_json_str(out, &decoded[key.from as usize]);
    }
    rt::push_byte(out, b':');
}

#[cold]
pub(crate) fn index_or_grow_slow(
    node: &mut Node,
    s: &[u8],
    decoded: &[Str],
    count: u64,
    has_h: bool,
    known_h: u64,
) {
    if node.hashes.is_empty() {
        buf_reserve(&mut node.hashes, count);
        for i in 0..count {
            node.hashes
                .push_grown(key_hash(field_key(node.fields[i as usize]), s, decoded));
        }
    } else {
        node.hashes.push_grown(if has_h {
            known_h
        } else {
            key_hash(
                field_key(node.fields[count.wrapping_sub(1) as usize]),
                s,
                decoded,
            )
        });
    }
    if 2u64.wrapping_mul(count) > node.slots.len() as u64 {
        let cap: u64 = if node.slots.is_empty() {
            64
        } else {
            (node.slots.len() as u64).wrapping_mul(2)
        };
        node.slots = vec![0; cap as usize];
        for i in 0..count {
            {
                let hash = node.hashes[i as usize];
                index_field_hash(&mut node.slots, i, hash)
            };
        }
    } else {
        let last: u64 = count.wrapping_sub(1);
        {
            let hash = node.hashes[last as usize];
            index_field_hash(&mut node.slots, last, hash)
        }
    }
}

#[inline]
pub fn index_or_grow_field_h(
    node: &mut Node,
    s: &[u8],
    decoded: &[Str],
    count: u64,
    has_h: bool,
    known_h: u64,
    known_slot: u64,
) {
    if has_h && 2u64.wrapping_mul(count) <= node.slots.len() as u64 {
        node.hashes.push_grown(known_h);
        node.slots[known_slot as usize] = count;
        return;
    }
    index_or_grow_slow(node, s, decoded, count, has_h, known_h);
}

#[inline]
pub fn index_or_grow_field(node: &mut Node, s: &[u8], decoded: &[Str], count: u64) {
    index_or_grow_field_h(node, s, decoded, count, false, 0, 0);
}

#[inline]
pub fn append_field_h(
    d: &mut Doc,
    raw: u64,
    s: &[u8],
    key: KeyRef,
    tag: u64,
    payload: u64,
    known_h: u64,
    known_slot: u64,
) {
    let prev_len: u64 = node_field_count(&d.nodes[raw as usize]);
    let count: u64 = prev_len.wrapping_add(1);
    let end: u64 = node_body_len(d, raw);
    let f: Field = Field {
        from: key.from,
        to: key.to,
        payload,
        end_tag: (end << 3) | tag,
    };
    if can_pool_field(d, raw, count) {
        pool_field_push(d, raw, f, count);
        return;
    }
    if d.nodes[raw as usize].pool_len > 0 {
        unpack_node_fields(d, raw, 4);
    }
    d.nodes[raw as usize].fields.push_grown(f);
    if count >= SMALL_TABLE_LIMIT {
        {
            let _ = &d.nodes[raw as usize];
            let has_h = !d.nodes[raw as usize].slots.is_empty();
            index_or_grow_field_h(
                &mut d.nodes[raw as usize],
                s,
                &d.decoded,
                count,
                has_h,
                known_h,
                known_slot,
            )
        };
    }
}

#[inline]
pub(crate) fn append_field_open_h(
    d: &mut Doc,
    raw: u64,
    s: &[u8],
    key: KeyRef,
    tag: u64,
    payload: u64,
    has_h: bool,
    known_h: u64,
    known_slot: u64,
) {
    let prev_len: u64 = node_field_count(&d.nodes[raw as usize]);
    let count: u64 = prev_len.wrapping_add(1);
    d.nodes[raw as usize].has_open = true;
    d.nodes[raw as usize].open_count = d.nodes[raw as usize].open_count.wrapping_add(1);
    if matches!(d.nodes[raw as usize].focus, Focus::Json) {
        if node_body_begin(d, raw) {
            write_key_into(&mut d.body_pool, prev_len > 0, s, &d.decoded, key);
            node_body_commit(d, raw, true);
        } else {
            write_key_into(
                &mut d.nodes[raw as usize].body,
                prev_len > 0,
                s,
                &d.decoded,
                key,
            );
        }
    }
    let end: u64 = node_body_len(d, raw);
    let f: Field = Field {
        from: key.from,
        to: key.to,
        payload,
        end_tag: (end << 3) | tag,
    };
    if can_pool_field(d, raw, count) {
        pool_field_push(d, raw, f, count);
        return;
    }
    if d.nodes[raw as usize].pool_len > 0 {
        unpack_node_fields(d, raw, 4);
    }
    d.nodes[raw as usize].fields.push_grown(f);
    if count >= SMALL_TABLE_LIMIT {
        index_or_grow_field_h(
            &mut d.nodes[raw as usize],
            s,
            &d.decoded,
            count,
            has_h,
            known_h,
            known_slot,
        );
    }
}

/// Appends a closed/sealed field to a fresh scratch `ROOT` node (`pool_len == 0`,
/// `body_len == 0`); open table/array fields go through `append_field_open_h`.
#[inline]
pub fn append_field(
    node: &mut Node,
    s: &[u8],
    decoded: &[Str],
    key: KeyRef,
    tag: u64,
    payload: u64,
) {
    let count: u64 = (node.fields.len() as u64).wrapping_add(1);
    let end: u64 = node.body.len() as u64;
    node.fields.push_grown(Field {
        from: key.from,
        to: key.to,
        payload,
        end_tag: (end << 3) | tag,
    });
    if count >= SMALL_TABLE_LIMIT {
        index_or_grow_field(node, s, decoded, count);
    }
}

/// Appends a non-open field with a pre-packed `end_tag` (used for `TAG_SPAN_STR` / `TAG_INLINE_SCALAR`).
#[inline]
pub fn append_field_raw_h(
    d: &mut Doc,
    raw: u64,
    s: &[u8],
    key: KeyRef,
    payload: u64,
    end_tag: u64,
    known_h: u64,
    known_slot: u64,
) {
    let count: u64 = node_field_count(&d.nodes[raw as usize]).wrapping_add(1);
    let f: Field = Field {
        from: key.from,
        to: key.to,
        payload,
        end_tag,
    };
    if can_pool_field(d, raw, count) {
        pool_field_push(d, raw, f, count);
        return;
    }
    if d.nodes[raw as usize].pool_len > 0 {
        unpack_node_fields(d, raw, 4);
    }
    d.nodes[raw as usize].fields.push_grown(f);
    if count >= SMALL_TABLE_LIMIT {
        {
            let _ = &d.nodes[raw as usize];
            let has_h = !d.nodes[raw as usize].slots.is_empty();
            index_or_grow_field_h(
                &mut d.nodes[raw as usize],
                s,
                &d.decoded,
                count,
                has_h,
                known_h,
                known_slot,
            )
        };
    }
}

pub fn open_child_field(f: Field, s: &[u8], at: u64) -> Result<Child, Error> {
    let tag: u64 = field_tag(f);
    if tag == TAG_TABLE {
        return Ok(Child::Table(NodeId { raw: f.payload }));
    }
    if tag == TAG_ARRAY {
        return Ok(Child::Array(ArrayId { raw: f.payload }));
    }
    if tag == TAG_SEALED_COMPOSITE || tag == TAG_CLOSED_COMPOSITE {
        return Err(err_at(s, at, "cannot extend an inline table or array"));
    }
    Err(err_at(s, at, "cannot open a table under a plain value"))
}

#[inline]
pub(crate) fn add_table_h(
    d: &mut Doc,
    s: &[u8],
    segs: &[SeekSeg],
    cur: NodeId,
    key: KeyRef,
    definition: Definition,
    known_h: u64,
    known_slot: u64,
) -> NodeId {
    let parent: Focus = d.nodes[cur.raw as usize].focus;
    let has_h: bool = !d.nodes[cur.raw as usize].slots.is_empty();
    let focus: Focus = key_focus(parent, segs, key, s, &d.decoded, d.hit_focus);
    let child: NodeId = new_table(d, definition, focus);
    select_child(d, parent, focus, Child::Table(child));
    append_field_open_h(
        d, cur.raw, s, key, TAG_TABLE, child.raw, has_h, known_h, known_slot,
    );
    child
}

pub fn doc_step_parent(
    d: &mut Doc,
    s: &[u8],
    segs: &[SeekSeg],
    at: u64,
    cur: NodeId,
    key: KeyRef,
    depth: &mut u64,
) -> Result<NodeId, Error> {
    *depth += 1;
    if *depth > MAX_DEPTH {
        return Err(err_at(s, at, "document nests deeper than 64 levels"));
    }
    let mut kh: u64 = 0;
    let mut kslot: u64 = 0;
    let hit: u64 = field_lookup_doc(
        &d.nodes[cur.raw as usize],
        &d.field_pool,
        s,
        &d.decoded,
        key,
        &mut kh,
        &mut kslot,
    );
    if hit != 0 {
        doc_release_key(d, key);
        let f: Field = node_field(&d.nodes[cur.raw as usize], &d.field_pool, hit - 1);
        return Ok(match open_child_field(f, s, at)? {
            Child::Table(id) => id,
            Child::Array(id) => {
                *depth += 1;
                let n: u64 = d.arrays[id.raw as usize].items.len() as u64;
                d.arrays[id.raw as usize].items[(n - 1) as usize]
            }
        });
    }
    Ok(add_table_h(
        d,
        s,
        segs,
        cur,
        key,
        Definition::Implicit,
        kh,
        kslot,
    ))
}

pub fn doc_step_dotted(
    d: &mut Doc,
    s: &[u8],
    segs: &[SeekSeg],
    at: u64,
    cur: NodeId,
    key: KeyRef,
) -> Result<NodeId, Error> {
    let section: NodeId = d.header_node;
    let mut kh: u64 = 0;
    let mut kslot: u64 = 0;
    let hit: u64 = field_lookup_doc(
        &d.nodes[cur.raw as usize],
        &d.field_pool,
        s,
        &d.decoded,
        key,
        &mut kh,
        &mut kslot,
    );
    if hit != 0 {
        doc_release_key(d, key);
        let f: Field = node_field(&d.nodes[cur.raw as usize], &d.field_pool, hit - 1);
        let id: NodeId = match open_child_field(f, s, at)? {
            Child::Table(id) => id,
            Child::Array(..) => {
                return Err(err_at(
                    s,
                    at,
                    "cannot extend an array of tables with a dotted key",
                ));
            }
        };
        let allowed: bool = match d.nodes[id.raw as usize].definition {
            Definition::Implicit => true,
            Definition::Dotted(origin) => origin == section,
            Definition::Explicit => false,
        };
        if !allowed {
            return Err(err_at(
                s,
                at,
                "cannot extend an already-defined table with a dotted key",
            ));
        }
        d.nodes[id.raw as usize].definition = Definition::Dotted(section);
        return Ok(id);
    }
    Ok(add_table_h(
        d,
        s,
        segs,
        cur,
        key,
        Definition::Dotted(section),
        kh,
        kslot,
    ))
}

/// Superseded array elements cannot be reopened. A discarded item's storage
/// is reusable even across unrelated intervening headers. The logical index
/// counts every header, including the ones whose storage we recycled.
pub fn append_item(d: &mut Doc, id: ArrayId, segs: &[SeekSeg]) -> NodeId {
    let count: u64 = d.arrays[id.raw as usize].count;
    let parent: Focus = d.arrays[id.raw as usize].focus;
    let focus: Focus = item_focus(parent, segs, count, d.hit_focus);
    d.arrays[id.raw as usize].count += 1;
    let n: u64 = d.arrays[id.raw as usize].items.len() as u64;
    let prev: NodeId = d.arrays[id.raw as usize].items[(n - 1) as usize];
    let tail: bool = is_tail_one(parent, segs);
    let pack: bool = !tail && matches!(parent, Focus::Json) && !d.nodes[prev.raw as usize].has_open;
    if pack || tail || matches!(d.nodes[prev.raw as usize].focus, Focus::Skip) {
        if tail {
            d.selected = None;
        }
        release_node_storage(d, prev, !pack);
        if pack {
            node_append_bytes(d, prev.raw, b"},{");
        }
        d.nodes[prev.raw as usize].focus = focus;
        select_child(d, parent, focus, Child::Table(prev));
        return prev;
    }
    let item: NodeId = new_table(d, Definition::Explicit, focus);
    d.arrays[id.raw as usize].items.push_grown(item);
    select_child(d, parent, focus, Child::Table(item));
    item
}

pub fn doc_finish_header(
    d: &mut Doc,
    s: &[u8],
    segs: &[SeekSeg],
    at: u64,
    owner: NodeId,
    depth: u64,
    key: KeyRef,
    array: bool,
    out_arr_id: &mut u64,
) -> Result<(), Error> {
    let level: u64 = depth + (if array { 2 } else { 1 });
    if level > MAX_DEPTH {
        return Err(err_at(s, at, "document nests deeper than 64 levels"));
    }
    let mut kh: u64 = 0;
    let mut kslot: u64 = 0;
    let hit: u64 = field_lookup_doc(
        &d.nodes[owner.raw as usize],
        &d.field_pool,
        s,
        &d.decoded,
        key,
        &mut kh,
        &mut kslot,
    );
    let child: NodeId = if hit != 0 {
        doc_release_key(d, key);
        let f: Field = node_field(&d.nodes[owner.raw as usize], &d.field_pool, hit - 1);
        match open_child_field(f, s, at)? {
            Child::Array(id) => {
                if !array {
                    return Err(err_at(
                        s,
                        at,
                        "cannot redefine an array of tables as a table",
                    ));
                }
                *out_arr_id = id.raw;
                append_item(d, id, segs)
            }
            Child::Table(id) => {
                if array || !matches!(d.nodes[id.raw as usize].definition, Definition::Implicit) {
                    return Err(err_at(s, at, "table is defined more than once"));
                }
                d.nodes[id.raw as usize].definition = Definition::Explicit;
                id
            }
        }
    } else if array {
        let parent: Focus = d.nodes[owner.raw as usize].focus;
        let has_h: bool = !d.nodes[owner.raw as usize].slots.is_empty();
        let focus: Focus = key_focus(parent, segs, key, s, &d.decoded, d.hit_focus);
        let first: Focus = item_focus(focus, segs, 0, d.hit_focus);
        let item: NodeId = new_table(d, Definition::Explicit, first);
        let id: ArrayId = new_array(d, focus, item);
        select_child(d, parent, focus, Child::Array(id));
        select_child(d, focus, first, Child::Table(item));
        append_field_open_h(d, owner.raw, s, key, TAG_ARRAY, id.raw, has_h, kh, kslot);
        *out_arr_id = id.raw;
        item
    } else {
        add_table_h(d, s, segs, owner, key, Definition::Explicit, kh, kslot)
    };
    d.header_node = child;
    d.header_depth = level;
    d.dot_len = 0;
    Ok(())
}

#[inline(always)]
pub(crate) fn inline_scalar_value(payload: u64, sub: u64) -> Value {
    if sub == INLINE_FALSE {
        Value::Bool(false)
    } else if sub == INLINE_TRUE {
        Value::Bool(true)
    } else if sub == INLINE_INT {
        Value::Int(payload as i64)
    } else {
        Value::Float(f64::from_bits(payload))
    }
}

pub(crate) fn materialize_field_value_str(d: &mut Doc, src: &str, f: Field) -> Value {
    let tag: u64 = field_tag(f);
    if tag == TAG_CLOSED_SCALAR || tag == TAG_CLOSED_COMPOSITE {
        return std::mem::replace(&mut d.values[f.payload as usize], Value::Bool(false));
    }
    if tag == TAG_TABLE {
        return materialize_node_str(d, src, NodeId { raw: f.payload });
    }
    if tag == TAG_ARRAY {
        let count: u64 = d.arrays[f.payload as usize].items.len() as u64;
        let mut items: Vec<Value> = Vec::with_capacity(count as usize);
        let mut i: u64 = 0;
        while i < count {
            let id: NodeId = d.arrays[f.payload as usize].items[i as usize];
            items.push_grown(materialize_node_str(d, src, id));
            i += 1;
        }
        return Value::Array(items);
    }
    Value::Bool(false)
}

#[inline(always)]
pub(crate) fn mat_leaf_val(d: &mut Doc, src: &str, payload: u64, end_tag: u64) -> Value {
    let tag: u64 = end_tag & TAG_MASK;
    if tag == TAG_SPAN_STR {
        Value::Str(Str::from(&src[payload as usize..(end_tag >> 3) as usize]))
    } else if tag == TAG_INLINE_SCALAR {
        inline_scalar_value(payload, end_tag >> 3)
    } else {
        std::mem::replace(&mut d.values[payload as usize], Value::Bool(false))
    }
}

/// Infallible materialization backed by a pre-validated `src` (`src.len == s.len`), avoiding
/// per-key/per-string UTF-8 re-validation and `Res<Value, Error>` SRET overhead.
pub fn materialize_node_str(d: &mut Doc, src: &str, id: NodeId) -> Value {
    let plen: u64 = d.nodes[id.raw as usize].pool_len;
    if plen > 0 {
        let pstart: u64 = d.nodes[id.raw as usize].pool_start;
        let mut entries: Vec<Entry> = Vec::with_capacity(plen as usize);
        // Pooled nodes come solely from `flush_keep_buf` under root `.Keep` (non-decoded keys, tags `>= TAG_CLOSED_SCALAR`).
        for i in pstart..pstart.wrapping_add(plen) {
            let (ff, ft, pay, et): (u64, u64, u64, u64) = (
                d.field_pool[i as usize].from,
                d.field_pool[i as usize].to,
                d.field_pool[i as usize].payload,
                d.field_pool[i as usize].end_tag,
            );
            entries.push_grown(Entry {
                key: Str::from(&src[ff as usize..(ft & KEY_END_MASK) as usize]),
                value: mat_leaf_val(d, src, pay, et),
            });
        }
        return Value::Table(entries);
    }
    let fields: Vec<Field> = std::mem::replace(&mut d.nodes[id.raw as usize].fields, Vec::new());
    let mut entries: Vec<Entry> = Vec::with_capacity(fields.len());
    for i in 0u64..fields.len() as u64 {
        let (ff, ft, pay, et): (u64, u64, u64, u64) = (
            fields[i as usize].from,
            fields[i as usize].to,
            fields[i as usize].payload,
            fields[i as usize].end_tag,
        );
        let key: Str = if (ft & KEY_DECODED) == 0 {
            Str::from(&src[ff as usize..(ft & KEY_END_MASK) as usize])
        } else {
            std::mem::replace(&mut d.decoded[ff as usize], Str::new())
        };
        let val: Value = if (et & TAG_MASK) >= TAG_CLOSED_SCALAR {
            mat_leaf_val(d, src, pay, et)
        } else {
            materialize_field_value_str(
                d,
                src,
                Field {
                    from: ff,
                    to: ft,
                    payload: pay,
                    end_tag: et,
                },
            )
        };
        entries.push_grown(Entry { key, value: val });
    }
    Value::Table(entries)
}

#[cold]
pub fn materialize_field_value(d: &mut Doc, s: &[u8], f: Field) -> Result<Value, Error> {
    let tag: u64 = field_tag(f);
    if tag == TAG_SPAN_STR {
        return Ok(Value::Str(decode_utf8(
            &s[f.payload as usize..field_end(f) as usize],
        )?));
    }
    if tag == TAG_INLINE_SCALAR {
        return Ok(inline_scalar_value(f.payload, field_end(f)));
    }
    if tag == TAG_CLOSED_SCALAR || tag == TAG_CLOSED_COMPOSITE {
        return Ok(std::mem::replace(
            &mut d.values[f.payload as usize],
            Value::Bool(false),
        ));
    }
    if tag == TAG_TABLE {
        return materialize_node(d, s, NodeId { raw: f.payload });
    }
    if tag == TAG_ARRAY {
        return materialize_child(d, s, Child::Array(ArrayId { raw: f.payload }));
    }
    Err(err_at(s, 0, "cannot materialize a discarded field"))
}

#[cold]
pub fn materialize_child(d: &mut Doc, s: &[u8], child: Child) -> Result<Value, Error> {
    match child {
        Child::Table(id) => materialize_node(d, s, id),
        Child::Array(arr) => {
            let count: u64 = d.arrays[arr.raw as usize].items.len() as u64;
            let mut items: Vec<Value> = Vec::with_capacity(count as usize);
            for i in 0..count {
                items.push_grown({
                    let id = d.arrays[arr.raw as usize].items[i as usize];
                    materialize_node(d, s, id)
                }?);
            }
            Ok(Value::Array(items))
        }
    }
}

#[cold]
pub fn materialize_node(d: &mut Doc, s: &[u8], id: NodeId) -> Result<Value, Error> {
    if id.raw >= d.nodes.len() as u64 {
        return Err(err_at(s, 0, "missing table node"));
    }
    let count: u64 = node_field_count(&d.nodes[id.raw as usize]);
    let mut entries: Vec<Entry> = Vec::with_capacity(count as usize);
    for i in 0..count {
        let f: Field = node_field(&d.nodes[id.raw as usize], &d.field_pool, i);
        let key: Str = if (f.to & KEY_DECODED) != 0 {
            std::mem::replace(&mut d.decoded[f.from as usize], Str::new())
        } else {
            decode_utf8(&s[f.from as usize..(f.to & KEY_END_MASK) as usize])?
        };
        let value: Value = materialize_field_value(d, s, f)?;
        entries.push_grown(Entry { key, value });
    }
    Ok(Value::Table(entries))
}

pub fn array_json(d: &Doc, array: ArrayId, out: &mut Bytes) {
    rt::push_byte(out, b'[');
    for j in 0..d.arrays[array.raw as usize].items.len() as u64 {
        if j > 0 {
            rt::push_byte(out, b',');
        }
        node_json(d, d.arrays[array.raw as usize].items[j as usize], out);
    }
    rt::push_byte(out, b']');
}

pub fn node_json_body(d: &Doc, id: NodeId, out: &mut Bytes) {
    let body = node_body_view(d, id.raw);
    if !d.nodes[id.raw as usize].has_open {
        rt::push_bytes(out, body);
        return;
    }
    let mut start: u64 = 0;
    let flen: u64 = node_field_count(&d.nodes[id.raw as usize]);
    for i in 0..flen {
        let f: Field = node_field(&d.nodes[id.raw as usize], &d.field_pool, i);
        let tag: u64 = field_tag(f);
        if tag == TAG_TABLE || tag == TAG_ARRAY {
            let fend: u64 = field_end(f);
            rt::push_bytes(out, &body[start as usize..fend as usize]);
            start = fend;
            if tag == TAG_TABLE {
                node_json(d, NodeId { raw: f.payload }, out);
            } else {
                array_json(d, ArrayId { raw: f.payload }, out);
            }
        }
    }
    rt::push_bytes(out, &body[start as usize..body.len()]);
}

/// Compact JSON is accumulated a table at a time. Each open member reserves
/// a gap after its key. Splice its (possibly reopened) child into that gap
/// only after parsing the last header.
#[inline(always)]
pub fn node_json(d: &Doc, id: NodeId, out: &mut Bytes) {
    rt::push_byte(out, b'{');
    node_json_body(d, id, out);
    rt::push_byte(out, b'}');
}
