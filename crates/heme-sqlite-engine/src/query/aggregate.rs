pub mod finish;
pub use finish::*;

use crate::*;

pub const BEST_NONE: u8 = 0;

pub const BEST_INT: u8 = 1;

pub const BEST_REAL: u8 = 2;

pub const BEST_OWNED: u8 = 3;

pub const KEY_ONLY_UNKNOWN: u8 = 0;

pub const KEY_ONLY_NO: u8 = 1;

pub const KEY_ONLY_YES: u8 = 2;

pub const KEY_ONLY_MULTI: u8 = 3;

pub const KEY_ONLY_MAX_COLS: u64 = 8;

pub const GROUP_SLOT_EMPTY: u64 = 0;

pub const GROUP_SLOT_TAG_MASK: u64 = 0xffff_ffff_0000_0000;

pub const GROUP_SLOT_ID_MASK: u64 = 0x0000_0000_ffff_ffff;

pub const GROUP_INDEX_INIT_CAP: u64 = 16;

pub const GROUP_INDEX_MAX_GROUPS: u64 = 0xffff_fffe;

/// Open-addressing hash index for distinct group keys stored contiguously in
/// `key_arena`. Each non-empty `u64` slot stores the high 32 bits of the key's
/// hash in bits 32..63 and the 1-based group id (`gid + 1`) in bits 0..31;
/// `0` marks an empty slot. `key_offs` is empty while 0 groups are indexed and
/// otherwise holds `count + 1` byte offsets so group `g` spans
/// `key_arena[key_offs[g]..key_offs[g + 1]]`.
#[derive(Debug)]
pub struct GroupIndex {
    pub slots: Vec<u64>,
    pub key_arena: Bytes,
    pub key_offs: Vec<u32>,
    pub hash_key: SipKey,
}

/// Integer sums stay exact until overflow or a non-integer input. A pure
/// integer overflow is reported at the end of the group, not silently rounded.
/// Rare per-aggregate state (`DISTINCT` sets, `GROUP_CONCAT` buffers, and
/// non-numeric `MIN`/`MAX` winners) lives lazily in `AggAux` behind 1-based
/// indices (`0` means unallocated), keeping each slot compact and zero-alloc.
/// For `MIN`/`MAX`, integer and real winners reuse `isum` and `sum` (tagged by
/// `best_tag`), since those fields are only touched by `SUM`/`AVG`/`TOTAL`.
#[derive(Clone, Copy, Debug)]
pub struct AggState {
    pub count: u64,
    pub isum: i64,
    pub sum: f64,
    pub correction: f64,
    pub text_id: u32,
    pub seen_id: u32,
    pub best_id: u32,
    pub best_tag: u8,
    pub real: bool,
    pub overflow: bool,
}

/// Out-of-line pools for aggregate state that is absent on the common path.
#[derive(Debug)]
pub struct AggAux {
    pub texts: Vec<Bytes>,
    pub seen: Vec<SecureMap<Vec<u8>, u8>>,
    pub bests: Vec<OwnedVal>,
    pub scratch: Bytes,
    pub hash_key: SipKey,
}

/// Ungrouped queries (`q.group_by.len() == 0`) keep their single group's states
/// in `Group.aggs` so direct ungrouped scan paths can index `groups[0].aggs`.
/// Grouped queries leave `Group.aggs` empty and store all states contiguously
/// in `Buckets.aggs` at `gi * n_aggs + a`. Sampled row payloads and metadata
/// live as slices in `Buckets`'s flat arenas rather than per-group vectors.
#[derive(Debug)]
pub struct Group {
    pub aggs: Vec<AggState>,
    pub rowid: i64,
    pub sample_off: u32,
    pub sample_len: u32,
    pub sample_cap: u32,
    pub rec_off: u32,
    pub rec_len: u32,
    pub rec_cap: u32,
    pub val_off: u32,
    pub val_len: u32,
    pub val_cap: u32,
    pub missing: bool,
    pub sampled: bool,
}

#[derive(Debug)]
pub struct Buckets {
    pub groups: Vec<Group>,
    pub index: GroupIndex,
    pub key: Bytes,
    pub retained: u64,
    pub aggs: Vec<AggState>,
    pub aux: AggAux,
    pub sample_bytes: Bytes,
    pub sample_types: Vec<u64>,
    pub sample_offs: Vec<u64>,
    pub sample_vals: Vec<Val>,
    pub dead_sample_bytes: u64,
    pub dead_sample_recs: u64,
    pub dead_sample_vals: u64,
    pub key_only: u8,
    pub key_col: u32,
    pub key_cols: [u32; 8],
    pub key_col_count: u8,
    pub poison_errs: Vec<KeyErr>,
}

#[inline]
pub fn new_buckets_with_key(hash_key: SipKey) -> Buckets {
    Buckets {
        groups: Vec::new(),
        index: GroupIndex {
            hash_key,
            slots: Vec::new(),
            key_arena: Bytes::new(),
            key_offs: Vec::new(),
        },
        key: Bytes::new(),
        aux: AggAux {
            hash_key,
            texts: Vec::new(),
            seen: Vec::new(),
            bests: Vec::new(),
            scratch: Bytes::new(),
        },
        retained: 0,
        aggs: Vec::new(),
        sample_bytes: Bytes::new(),
        sample_types: Vec::new(),
        sample_offs: Vec::new(),
        sample_vals: Vec::new(),
        dead_sample_bytes: 0,
        dead_sample_recs: 0,
        dead_sample_vals: 0,
        key_only: 0,
        key_col: 0,
        key_cols: [0; 8],
        key_col_count: 0,
        poison_errs: Vec::new(),
    }
}

/// Keyed constructor is `new_buckets_with_key`; passes the all-zero `SipKey`.
#[inline]
pub fn new_buckets() -> Buckets {
    new_buckets_with_key(default_hash_key())
}

#[inline(always)]
pub fn group_key_hash_with(hash_key: SipKey, key: &[u8]) -> u64 {
    hash_key.hash13(key)
}

/// Keyed hash is `group_key_hash_with`; passes the all-zero `SipKey`.
#[inline(always)]
pub fn group_key_hash(key: &[u8]) -> u64 {
    group_key_hash_with(default_hash_key(), key)
}

#[inline(always)]
pub fn group_index_len(idx: &GroupIndex) -> u64 {
    let n = idx.key_offs.len() as u64;
    if n == 0 { 0 } else { n - 1 }
}

#[inline(always)]
pub fn group_offs_len(offs: &[u32]) -> u64 {
    if offs.is_empty() {
        0
    } else {
        offs.len() as u64 - 1
    }
}

/// Inline byte equality for short canonical group keys (up to 64 bytes, with a
/// 2-load fast path for 9-byte `KEY_INT`), avoiding out-of-line `common_prefix_len`.
#[inline(always)]
pub fn group_key_eq(a: &[u8], b: &[u8]) -> bool {
    let n = a.len() as u64;
    if n != b.len() as u64 {
        return false;
    }
    if n == 9 {
        return a[0] == b[0] && load_u64_le(a, 1) == load_u64_le(b, 1);
    }
    if n <= 64 {
        let mut i: u64 = 0;
        while i.wrapping_add(8) <= n {
            if load_u64_le(a, i) != load_u64_le(b, i) {
                return false;
            }
            i = i.wrapping_add(8);
        }
        if i < n {
            if n >= 8 {
                return load_u64_le(a, n.wrapping_sub(8)) == load_u64_le(b, n.wrapping_sub(8));
            }
            while i < n {
                if a[i as usize] != b[i as usize] {
                    return false;
                }
                i = i.wrapping_add(1);
            }
        }
        return true;
    }
    a == b
}

/// Inline copy of `src` into `dst[at..at + src.len]` using 8-byte unaligned moves.
/// Caller guarantees `at + src.len <= dst.len`.
#[inline(always)]
pub fn copy_small_key(dst: &mut [u8], at: u64, src: &[u8]) {
    if !src.is_empty() {
        let _ = copy_into(&mut dst[at as usize..(at + src.len() as u64) as usize], src);
    }
}

/// Probe for `key` with precomputed `hash`. Returns `(found, slot_or_gid)`:
/// when `found` is true, the second element is the matching 0-based `gid`;
/// when false, it is the empty slot index (meaningful when `slots.len > 0`).
#[inline(always)]
pub fn group_index_probe(
    slots: &[u64],
    arena: &[u8],
    offs: &[u32],
    key: &[u8],
    hash: u64,
) -> (bool, u64) {
    let cap = slots.len() as u64;
    if cap == 0 {
        return (false, 0);
    }
    let mask: u64 = cap.wrapping_sub(1);
    let tag: u64 = hash & GROUP_SLOT_TAG_MASK;
    let mut pos: u64 = hash & mask;
    for _ in 0..cap {
        let s = slots[pos as usize];
        if s == GROUP_SLOT_EMPTY {
            return (false, pos);
        }
        if (s & GROUP_SLOT_TAG_MASK) == tag {
            let gid: u64 = (s & GROUP_SLOT_ID_MASK).wrapping_sub(1);
            let ks = offs[gid as usize] as u64;
            let ke = offs[gid.wrapping_add(1) as usize] as u64;
            if ke.wrapping_sub(ks) == key.len() as u64
                && group_key_eq(&arena[ks as usize..ke as usize], key)
            {
                return (true, gid);
            }
        }
        pos = pos.wrapping_add(1) & mask;
    }
    (false, 0)
}

#[cold]
pub fn group_index_grow(idx: &mut GroupIndex) {
    let old_cap = idx.slots.len() as u64;
    let new_cap: u64 = if old_cap == 0 {
        GROUP_INDEX_INIT_CAP
    } else {
        old_cap.wrapping_mul(2)
    };
    let mut next = vec![GROUP_SLOT_EMPTY; new_cap as usize];
    let mask: u64 = new_cap.wrapping_sub(1);
    let count = group_index_len(idx);
    let arena = &idx.key_arena;
    let offs = &idx.key_offs;
    for gid in 0..count {
        let h = group_key_hash_with(
            idx.hash_key,
            &arena[offs[gid as usize] as u64 as usize
                ..offs[gid.wrapping_add(1) as usize] as u64 as usize],
        );
        let entry: u64 = (h & GROUP_SLOT_TAG_MASK) | gid.wrapping_add(1);
        let mut pos: u64 = h & mask;
        while next[pos as usize] != GROUP_SLOT_EMPTY {
            pos = pos.wrapping_add(1) & mask;
        }
        next[pos as usize] = entry;
    }
    idx.slots = next;
}

/// Append a new distinct `key` into `idx` at `slot_hint`, growing `slots` first
/// to keep load factor at most 0.70. Caller enforces `GROUP_INDEX_MAX_GROUPS`
/// and `key_arena.len() + key.len <= std.u32.MAX`.
#[inline]
pub fn group_index_insert_hashed(
    idx: &mut GroupIndex,
    key: &[u8],
    hash: u64,
    slot_hint: u64,
) -> u64 {
    let gid = group_index_len(idx);
    let cap = idx.slots.len() as u64;
    let mut pos = slot_hint;
    if cap == 0 || gid.wrapping_add(1).wrapping_mul(10) > cap.wrapping_mul(7) {
        group_index_grow(idx);
        let mask: u64 = (idx.slots.len() as u64).wrapping_sub(1);
        pos = hash & mask;
        while idx.slots[pos as usize] != GROUP_SLOT_EMPTY {
            pos = pos.wrapping_add(1) & mask;
        }
    }
    if idx.key_offs.is_empty() {
        idx.key_offs.push(0);
    }
    if !key.is_empty() {
        idx.key_arena.extend_from_slice(key);
    }
    idx.key_offs.push(idx.key_arena.len() as u64 as u32);
    idx.slots[pos as usize] = (hash & GROUP_SLOT_TAG_MASK) | gid.wrapping_add(1);
    gid
}

pub fn push_group(q: &Query, buckets: &mut Buckets) {
    let n = q.agg_args.len() as u64;
    if q.group_by.is_empty() {
        let mut aggs = Vec::with_capacity(n as usize);
        for _ in 0..n {
            aggs.push(AggState {
                count: 0,
                isum: 0,
                sum: 0.0,
                correction: 0.0,
                text_id: 0,
                seen_id: 0,
                best_id: 0,
                best_tag: 0,
                real: false,
                overflow: false,
            });
        }
        buckets.groups.push(Group {
            aggs,
            rowid: 0,
            missing: true,
            sample_off: 0,
            sample_len: 0,
            sample_cap: 0,
            rec_off: 0,
            rec_len: 0,
            rec_cap: 0,
            val_off: 0,
            val_len: 0,
            val_cap: 0,
            sampled: false,
        });
    } else {
        for _ in 0..n {
            buckets.aggs.push(AggState {
                count: 0,
                isum: 0,
                sum: 0.0,
                correction: 0.0,
                text_id: 0,
                seen_id: 0,
                best_id: 0,
                best_tag: 0,
                real: false,
                overflow: false,
            });
        }
        buckets.groups.push(Group {
            aggs: Vec::new(),
            rowid: 0,
            missing: true,
            sample_off: 0,
            sample_len: 0,
            sample_cap: 0,
            rec_off: 0,
            rec_len: 0,
            rec_cap: 0,
            val_off: 0,
            val_len: 0,
            val_cap: 0,
            sampled: false,
        });
    }
}

/// Neumaier compensation keeps small terms when large inputs cancel.
pub fn accumulate(a: &mut AggState, value: f64) {
    let sum = a.sum + value;
    if a.sum.abs() > value.abs() {
        a.correction += (a.sum - sum) + value;
    } else {
        a.correction += (value - sum) + a.sum;
    }
    a.sum = sum;
}

pub fn accumulate_int(a: &mut AggState, value: i64) {
    if value > 9_007_199_254_740_991 || value < -9_007_199_254_740_991 {
        let low: i64 = value % 16384;
        accumulate(a, (value - low) as f64);
        accumulate(a, low as f64);
    } else {
        accumulate(a, value as f64);
    }
}

/// Stay exact while the sum fits. Overflow leaves the state untouched so the
/// numeric step can seed compensation from the last exact sum.
#[inline(always)]
pub fn exact_term(a: &mut AggState, i: i64) -> bool {
    if a.real {
        return false;
    }
    let Some(next) = add_i(a.isum, i) else {
        return false;
    };
    a.isum = next;
    true
}

pub fn add_number(a: &mut AggState, v: Val, buf: Buf<'_>) {
    let num = if is_text(v) {
        parse_numeric(val_bytes(v, buf), true)
            .unwrap_or_else(|| Val::Real(real_of(numeric(v, buf))))
    } else {
        v
    };
    if let Val::Int(i) = num
        && !a.real
    {
        if exact_term(a, i) {
            return;
        }
        a.overflow = true;
    }
    if !a.real {
        let seed = a.isum;
        a.real = true;
        accumulate_int(a, seed);
    }
    if let Val::Int(i) = num {
        accumulate_int(a, i);
    } else {
        a.overflow = false;
        accumulate(a, real_of(numeric(num, buf)));
    }
}

/// Compare borrowed candidates; only the winner needs a copy.
pub fn beats(v: Val, buf: Buf<'_>, best: &OwnedVal, func: Aggregate, coll: Collation) -> bool {
    if matches!(best, OwnedVal::Null) {
        return true;
    }
    let w = owned_ref(best, 0, BytesIn::Literals);
    let bytes = match best {
        OwnedVal::Text(s) => s,
        OwnedVal::Blob(s) => s,
        _ => &b""[..],
    };
    let ord = if is_text(v) && is_text(w) {
        compare_text(val_bytes(v, buf), bytes, coll)
    } else if class_rank(v) == 3 && class_rank(w) == 3 {
        bytes_cmp(val_bytes(v, buf), bytes)
    } else {
        // Mixed classes compare by class alone; numeric pairs need no bytes.
        sort_cmp(v, w, buf)
    };
    if matches!(func, Aggregate::Min) {
        matches!(ord, Ordering::Less)
    } else {
        matches!(ord, Ordering::Greater)
    }
}

#[inline]
pub fn beats_state(
    v: Val,
    buf: Buf<'_>,
    a: AggState,
    aux: &AggAux,
    func: Aggregate,
    coll: Collation,
) -> bool {
    if a.best_tag == BEST_NONE {
        return true;
    }
    if a.best_tag == BEST_INT {
        if let Val::Int(i) = v {
            return if matches!(func, Aggregate::Min) {
                i < a.isum
            } else {
                i > a.isum
            };
        }
        return beats(v, buf, &OwnedVal::Int(a.isum), func, coll);
    }
    if a.best_tag == BEST_REAL {
        return beats(v, buf, &OwnedVal::Real(a.sum), func, coll);
    }
    beats(
        v,
        buf,
        &aux.bests[(a.best_id as u64 - 1) as usize],
        func,
        coll,
    )
}

#[inline]
pub fn best_bytes_len(a: AggState, aux: &AggAux) -> u64 {
    if a.best_tag != BEST_OWNED {
        return 0;
    }
    match &aux.bests[(a.best_id as u64 - 1) as usize] {
        OwnedVal::Text(s) => s.len() as u64,
        OwnedVal::Blob(s) => s.len() as u64,
        _ => 0,
    }
}

pub fn set_best(v: Val, buf: Buf<'_>, a: &mut AggState, aux: &mut AggAux) {
    if let Val::Int(i) = v {
        if a.best_tag == BEST_OWNED {
            aux.bests[(a.best_id as u64 - 1) as usize] = OwnedVal::Null;
        }
        a.best_tag = BEST_INT;
        a.isum = i;
        return;
    }
    if let Val::Real(f) = v {
        if a.best_tag == BEST_OWNED {
            aux.bests[(a.best_id as u64 - 1) as usize] = OwnedVal::Null;
        }
        a.best_tag = BEST_REAL;
        a.sum = f;
        return;
    }
    let ov = owned_of(v, buf);
    if a.best_id != 0 {
        aux.bests[(a.best_id as u64 - 1) as usize] = ov;
    } else {
        aux.bests.push(ov);
        a.best_id = aux.bests.len() as u64 as u32;
    }
    a.best_tag = BEST_OWNED;
}

pub fn concat_value(
    v: Val,
    buf: Buf<'_>,
    bytes: &mut Bytes,
    retained: &mut u64,
) -> Result<(), Error> {
    let n = bytes.len() as u64;
    if val_bytes(v, buf).len() as u64 + n > MAX_BUFFERED_RECORD {
        return Err(Error::ResourceLimit);
    }
    push_val(v, buf, bytes);
    charge(retained, bytes.len() as u64 - n)
}

pub fn add_distinct(
    v: Val,
    buf: Buf<'_>,
    coll: Collation,
    state: &mut AggState,
    aux: &mut AggAux,
    retained: &mut u64,
) -> Result<bool, Error> {
    aux.scratch.clear();
    append_key(v, buf, coll, &mut aux.scratch);
    let kv = &aux.scratch;
    if state.seen_id == 0 {
        charge(retained, kv.len() as u64 + 64)?;
        let mut m = SecureMap::with_key(aux.hash_key);
        m.insert(own_bytes(kv), 1);
        aux.seen.push(m);
        state.seen_id = aux.seen.len() as u64 as u32;
        return Ok(true);
    }
    let si: u64 = state.seen_id as u64 - 1;
    if aux.seen[si as usize].index_of(kv).is_some() {
        return Ok(false);
    }
    charge(retained, kv.len() as u64 + 64)?;
    aux.seen[si as usize].insert(own_bytes(kv), 1);
    Ok(true)
}

pub fn add_concat(
    spec: AggArg,
    v: Val,
    separator: Val,
    buf: Buf<'_>,
    count: u64,
    state: &mut AggState,
    aux: &mut AggAux,
    retained: &mut u64,
) -> Result<(), Error> {
    if state.text_id == 0 {
        aux.texts.push(Bytes::new());
        state.text_id = aux.texts.len() as u64 as u32;
    }
    let ti: u64 = state.text_id as u64 - 1;
    if count > 1 {
        if spec.separator.is_some() {
            concat_value(separator, buf, &mut aux.texts[ti as usize], retained)?;
        } else {
            charge(retained, 1)?;
            aux.texts[ti as usize].push(b',');
        }
    }
    concat_value(v, buf, &mut aux.texts[ti as usize], retained)
}

pub fn add_agg(
    spec: AggArg,
    v: Val,
    separator: Val,
    buf: Buf<'_>,
    coll: Collation,
    state: &mut AggState,
    aux: &mut AggAux,
    retained: &mut u64,
) -> Result<bool, Error> {
    if matches!(v, Val::Null) {
        return Ok(
            matches!(spec.func, Aggregate::Min | Aggregate::Max) && state.best_tag == BEST_NONE
        );
    }
    if spec.distinct && !add_distinct(v, buf, coll, state, aux, retained)? {
        return Ok(false);
    }
    state.count += 1;
    match spec.func {
        Aggregate::Count => {}
        Aggregate::Concat => {
            let count = state.count;
            add_concat(spec, v, separator, buf, count, state, aux, retained)
        }?,
        Aggregate::Sum | Aggregate::Avg | Aggregate::Total => add_number(state, v, buf),
        Aggregate::Min | Aggregate::Max => {
            if beats_state(v, buf, *state, aux, spec.func, coll) {
                let old = best_bytes_len(*state, aux);
                let add = val_bytes(v, buf).len() as u64;
                if add > old {
                    charge(retained, add - old)?;
                } else {
                    *retained -= old - add;
                }
                set_best(v, buf, state, aux);
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Finalize a scalar aggregate (`COUNT`, `SUM`, `AVG`, `TOTAL`) without touching
/// `aux` or `tmp`.
#[inline]
pub fn scalar_group_result(a: AggState, func: Aggregate) -> Result<Val, Error> {
    if matches!(func, Aggregate::Count) {
        return Ok(Val::Int(a.count as i64));
    }
    if a.count == 0 {
        return Ok(if matches!(func, Aggregate::Total) {
            Val::Real(0.0)
        } else {
            Val::Null
        });
    }
    if matches!(func, Aggregate::Sum) {
        if a.overflow {
            return Err(Error::IntegerOverflow);
        }
        if !a.real {
            return Ok(Val::Int(a.isum));
        }
    }
    let mut sum = if a.real { a.sum } else { a.isum as f64 };
    if a.correction.abs() < f64::INFINITY {
        sum += a.correction;
    }
    if sum.is_nan() {
        return Ok(Val::Null);
    }
    if matches!(func, Aggregate::Avg) {
        return Ok(Val::Real(sum / a.count as f64));
    }
    Ok(Val::Real(sum))
}

pub fn group_result(
    a: AggState,
    func: Aggregate,
    aux: &AggAux,
    tmp: &mut Bytes,
) -> Result<Val, Error> {
    if matches!(func, Aggregate::Count) {
        return Ok(Val::Int(a.count as i64));
    }
    if matches!(func, Aggregate::Min | Aggregate::Max) {
        if a.best_tag == BEST_NONE {
            return Ok(Val::Null);
        }
        if a.best_tag == BEST_INT {
            return Ok(Val::Int(a.isum));
        }
        if a.best_tag == BEST_REAL {
            return Ok(Val::Real(a.sum));
        }
        return lend_owned(
            &aux.bests[(a.best_id as u64 - 1) as usize],
            BytesIn::Computed,
            tmp,
        );
    }
    if matches!(func, Aggregate::Concat) {
        if a.count == 0 {
            return Ok(Val::Null);
        }
        let bytes: &[u8] = if a.text_id == 0 {
            &b""[..]
        } else {
            &aux.texts[(a.text_id as u64 - 1) as usize]
        };
        return computed(bytes, true, tmp);
    }
    scalar_group_result(a, func)
}

pub fn group_index_exact(
    q: &Query,
    row: RowView<'_>,
    tmp: &mut Bytes,
    buckets: &mut Buckets,
) -> Result<(u64, bool), Error> {
    if q.group_by.is_empty() {
        if !buckets.groups.is_empty() {
            return Ok((0, false));
        }
        return Ok((group_for_key(q, buckets)?, false));
    }
    buckets.key.clear();
    let mut all_exact = true;
    for &e in q.group_by.iter() {
        let v = eval_leaf(q, row, gs_target(q, e), tmp)?;
        if matches!(v, Val::Real(_)) {
            all_exact = false;
        }
        let buf = row.buf(q, tmp);
        let bl = val_bytes(v, buf).len() as u64;
        if bl > MAX_RETAINED || buckets.key.len() as u64 + 9 > MAX_RETAINED - bl {
            return Err(Error::ResourceLimit);
        }
        append_key(v, buf, expr_coll(q, e), &mut buckets.key);
    }
    Ok((group_for_key_grouped(q, buckets)?, all_exact))
}

pub fn group_index(
    q: &Query,
    row: RowView<'_>,
    tmp: &mut Bytes,
    buckets: &mut Buckets,
) -> Result<u64, Error> {
    let (gi, _) = group_index_exact(q, row, tmp, buckets)?;
    Ok(gi)
}

/// Usable byte capacity of the backing class chosen by `std.bytes.Bytes.with_capacity(n)`
/// (mirrors `std.rt.buf_class_usable`: `24..4096` across the 15 cached classes leaving 8 trailing
/// guard bytes, exact `n` above 4096; under `BLOOD_RT_GUARD=1` every allocation stays exact `n`,
/// which is always `<= arena_slab_cap(n)`).
#[inline]
pub fn arena_slab_cap(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    if n <= 24 {
        return 24;
    }
    if n <= 56 {
        return 56;
    }
    if n <= 64 {
        return 64;
    }
    if n <= 96 {
        return 96;
    }
    if n <= 128 {
        return 128;
    }
    if n <= 192 {
        return 192;
    }
    if n <= 256 {
        return 256;
    }
    if n <= 384 {
        return 384;
    }
    if n <= 512 {
        return 512;
    }
    if n <= 768 {
        return 768;
    }
    if n <= 1024 {
        return 1024;
    }
    if n <= 1536 {
        return 1536;
    }
    if n <= 2048 {
        return 2048;
    }
    if n <= 3072 {
        return 3072;
    }
    if n <= 4096 {
        return 4096;
    }
    n
}

/// Pre-grow `arena` via a fresh bounded allocation so `Bytes.grow` (and `buf_grow_u8`)
/// cannot double its backing capacity past `MAX_RETAINED`, charging the full usable
/// capacity into `retained`. Leaves `arena` and `retained` untouched on error.
#[cold]
pub fn group_key_grow_multi(
    cur_cap: u64,
    cur_len: u64,
    want: u64,
    fixed: u64,
    arena: &mut Bytes,
    retained: &mut u64,
) -> Result<(), Error> {
    let non_arena: u64 = (*retained - cur_cap) + fixed;
    let avail: u64 = MAX_RETAINED - non_arena;
    let min_cap = arena_slab_cap(want);
    if min_cap > avail {
        return Err(Error::ResourceLimit);
    }
    let doubled: u64 = if cur_cap == 0 {
        want.max(64)
    } else if cur_cap > MAX_RETAINED / 2 {
        MAX_RETAINED
    } else {
        want.max(cur_cap * 2)
    };
    let doubled_cap = arena_slab_cap(doubled);
    let next_cap: u64 = if doubled_cap <= avail {
        doubled_cap
    } else {
        let half: u64 = cur_cap + (avail - cur_cap) / 2;
        let mid_cap = arena_slab_cap(want.max(half));
        if mid_cap <= avail { mid_cap } else { min_cap }
    };
    let mut next = Bytes::with_capacity(next_cap as usize);
    let actual_cap = next.capacity() as u64;
    if actual_cap < want || actual_cap > avail {
        return Err(Error::ResourceLimit);
    }
    if cur_len > 0 {
        next.extend_from_slice(arena);
    }
    *arena = next;
    *retained = non_arena + actual_cap;
    Ok(())
}

/// Charge a new `KEY_ONLY_MULTI` group against `retained`, keeping `retained >= arena.cap()`
/// and `retained <= MAX_RETAINED`. Callers always initialize `key_only` via `init_key_only`
/// before the first insert, so `arena.cap()` is charged from the very first allocation.
#[inline]
pub fn group_key_charge_multi(
    n_aggs: u64,
    key_len: u64,
    arena: &mut Bytes,
    retained: &mut u64,
) -> Result<(), Error> {
    if n_aggs > (MAX_RETAINED - 224) / 224 {
        return Err(Error::ResourceLimit);
    }
    let fixed: u64 = 224 + 224 * n_aggs;
    let cur_cap = arena.capacity() as u64;
    let cur_len = arena.len() as u64;
    if *retained < cur_cap {
        return Err(Error::Corrupt);
    }
    if *retained > MAX_RETAINED - fixed {
        return Err(Error::ResourceLimit);
    }
    let want: u64 = cur_len + key_len;
    if want <= cur_cap {
        *retained += fixed;
        return Ok(());
    }
    group_key_grow_multi(cur_cap, cur_len, want, fixed, arena, retained)
}

#[cold]
pub fn group_for_key_insert_slice(
    q: &Query,
    kv: &[u8],
    h: u64,
    slot_hint: u64,
    buckets: &mut Buckets,
) -> Result<u64, Error> {
    let id = buckets.groups.len() as u64;
    if group_index_len(&buckets.index) != id {
        return Err(Error::Corrupt);
    }
    if id >= GROUP_INDEX_MAX_GROUPS
        || kv.len() as u64 > u32::MAX as u64 - buckets.index.key_arena.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    if buckets.key_only == KEY_ONLY_MULTI {
        group_key_charge_multi(
            q.agg_args.len() as u64,
            kv.len() as u64,
            &mut buckets.index.key_arena,
            &mut buckets.retained,
        )?;
    } else {
        charge(
            &mut buckets.retained,
            kv.len() as u64 + 224 + 224 * q.agg_args.len() as u64,
        )?;
    }
    let _ = group_index_insert_hashed(&mut buckets.index, kv, h, slot_hint);
    push_group(q, buckets);
    Ok(id)
}

#[cold]
pub fn group_for_key_insert(
    q: &Query,
    h: u64,
    slot_hint: u64,
    buckets: &mut Buckets,
) -> Result<u64, Error> {
    let id = buckets.groups.len() as u64;
    let key_len = buckets.key.len() as u64;
    if group_index_len(&buckets.index) != id {
        return Err(Error::Corrupt);
    }
    if id >= GROUP_INDEX_MAX_GROUPS
        || key_len > u32::MAX as u64 - buckets.index.key_arena.len() as u64
    {
        return Err(Error::ResourceLimit);
    }
    if buckets.key_only == KEY_ONLY_MULTI {
        group_key_charge_multi(
            q.agg_args.len() as u64,
            key_len,
            &mut buckets.index.key_arena,
            &mut buckets.retained,
        )?;
    } else {
        charge(
            &mut buckets.retained,
            key_len + 224 + 224 * q.agg_args.len() as u64,
        )?;
    }
    let kv = &buckets.key;
    let _ = group_index_insert_hashed(&mut buckets.index, kv, h, slot_hint);
    push_group(q, buckets);
    Ok(id)
}

/// Resolve a canonical key slice directly without writing `buckets.key`.
/// Caller must ensure `q.group_by.len() > 0` and not inspect `buckets.key` after.
pub fn group_for_key_slice(q: &Query, kv: &[u8], buckets: &mut Buckets) -> Result<u64, Error> {
    let h = group_key_hash_with(buckets.index.hash_key, kv);
    let (found, slot_or_gid) = group_index_probe(
        &buckets.index.slots,
        &buckets.index.key_arena,
        &buckets.index.key_offs,
        kv,
        h,
    );
    if found {
        return Ok(slot_or_gid);
    }
    group_for_key_insert_slice(q, kv, h, slot_or_gid, buckets)
}

/// Resolve a canonical key stored in `buckets.key` (`q.group_by.len() > 0`).
pub fn group_for_key_grouped(q: &Query, buckets: &mut Buckets) -> Result<u64, Error> {
    let kv = &buckets.key;
    let h = group_key_hash_with(buckets.index.hash_key, kv);
    let (found, slot_or_gid) = group_index_probe(
        &buckets.index.slots,
        &buckets.index.key_arena,
        &buckets.index.key_offs,
        kv,
        h,
    );
    if found {
        return Ok(slot_or_gid);
    }
    group_for_key_insert(q, h, slot_or_gid, buckets)
}

/// Both scans resolve a canonical key here, including the retained-byte charge.
pub fn group_for_key(q: &Query, buckets: &mut Buckets) -> Result<u64, Error> {
    if q.group_by.is_empty() {
        if !buckets.groups.is_empty() {
            return Ok(0);
        }
        charge(&mut buckets.retained, 224 + 224 * q.agg_args.len() as u64)?;
        push_group(q, buckets);
        return Ok(0);
    }
    group_for_key_grouped(q, buckets)
}

pub fn compact_sample_bytes(buckets: &mut Buckets) {
    let mut live: u64 = 0;
    for i in 0..buckets.groups.len() as u64 {
        live += buckets.groups[i as usize].sample_len as u64;
    }
    let mut next = Bytes::with_capacity(live as usize);
    let src = &buckets.sample_bytes;
    for g in buckets.groups.iter_mut() {
        let n = g.sample_len as u64;
        let off = g.sample_off as u64;
        g.sample_off = next.len() as u64 as u32;
        g.sample_cap = n as u32;
        if n > 0 {
            next.extend_from_slice(&src[off as usize..(off + n) as usize]);
        }
    }
    buckets.sample_bytes = next;
    buckets.dead_sample_bytes = 0;
}

pub fn compact_sample_recs(buckets: &mut Buckets) {
    let mut live: u64 = 0;
    for i in 0..buckets.groups.len() as u64 {
        live += buckets.groups[i as usize].rec_len as u64;
    }
    let mut next_t = Vec::with_capacity(live as usize);
    let mut next_o = Vec::with_capacity(live as usize);
    for g in buckets.groups.iter_mut() {
        let n = g.rec_len as u64;
        let off = g.rec_off as u64;
        g.rec_off = next_t.len() as u64 as u32;
        g.rec_cap = n as u32;
        for k in 0..n {
            next_t.push(buckets.sample_types[(off + k) as usize]);
            next_o.push(buckets.sample_offs[(off + k) as usize]);
        }
    }
    buckets.sample_types = next_t;
    buckets.sample_offs = next_o;
    buckets.dead_sample_recs = 0;
}

pub fn compact_sample_vals(buckets: &mut Buckets) {
    let mut live: u64 = 0;
    for i in 0..buckets.groups.len() as u64 {
        live += buckets.groups[i as usize].val_len as u64;
    }
    let mut next = Vec::with_capacity(live as usize);
    for g in buckets.groups.iter_mut() {
        let n = g.val_len as u64;
        let off = g.val_off as u64;
        g.val_off = next.len() as u64 as u32;
        g.val_cap = n as u32;
        for k in 0..n {
            next.push(buckets.sample_vals[(off + k) as usize]);
        }
    }
    buckets.sample_vals = next;
    buckets.dead_sample_vals = 0;
}

pub fn save_sample(row: RowView<'_>, gi: u64, buckets: &mut Buckets) -> Result<(), Error> {
    let old_bytes: u64 = buckets.groups[gi as usize].sample_len as u64
        + 16 * buckets.groups[gi as usize].rec_len as u64
        + 24 * buckets.groups[gi as usize].val_len as u64;
    let pn = row.payload.len() as u64;
    let rn = row.types.len() as u64;
    let vn = row.values.len() as u64;
    let new_bytes: u64 = pn + 16 * rn + 24 * vn;
    if new_bytes > old_bytes {
        charge(&mut buckets.retained, new_bytes - old_bytes)?;
    } else {
        buckets.retained -= old_bytes - new_bytes;
    }
    if pn == 0 {
        buckets.groups[gi as usize].sample_len = 0;
    } else if pn <= buckets.groups[gi as usize].sample_cap as u64 {
        copy_bytes(
            &mut buckets.sample_bytes,
            buckets.groups[gi as usize].sample_off as u64,
            row.payload,
            0,
            pn,
        );
        buckets.groups[gi as usize].sample_len = pn as u32;
    } else {
        buckets.dead_sample_bytes += buckets.groups[gi as usize].sample_cap as u64;
        buckets.groups[gi as usize].sample_len = 0;
        buckets.groups[gi as usize].sample_cap = 0;
        let used = buckets.sample_bytes.len() as u64;
        if used > 65536
            && (buckets.dead_sample_bytes * 2 > used || used > buckets.retained * 2 + 65536)
        {
            compact_sample_bytes(buckets);
        } else if used > u32::MAX as u64 - pn {
            compact_sample_bytes(buckets);
        }
        let off = buckets.sample_bytes.len() as u64;
        buckets.sample_bytes.extend_from_slice(row.payload);
        buckets.groups[gi as usize].sample_off = off as u32;
        buckets.groups[gi as usize].sample_len = pn as u32;
        buckets.groups[gi as usize].sample_cap = pn as u32;
    }
    if rn == 0 {
        buckets.groups[gi as usize].rec_len = 0;
    } else if rn <= buckets.groups[gi as usize].rec_cap as u64 {
        let off = buckets.groups[gi as usize].rec_off as u64;
        for k in 0..rn {
            buckets.sample_types[(off + k) as usize] = row.types[k as usize];
            buckets.sample_offs[(off + k) as usize] = row.offsets[k as usize];
        }
        buckets.groups[gi as usize].rec_len = rn as u32;
    } else {
        buckets.dead_sample_recs += buckets.groups[gi as usize].rec_cap as u64;
        buckets.groups[gi as usize].rec_len = 0;
        buckets.groups[gi as usize].rec_cap = 0;
        let used = buckets.sample_types.len() as u64;
        if used > 4096
            && (buckets.dead_sample_recs * 2 > used || used * 16 > buckets.retained * 2 + 65536)
        {
            compact_sample_recs(buckets);
        } else if used > u32::MAX as u64 - rn {
            compact_sample_recs(buckets);
        }
        let off = buckets.sample_types.len() as u64;
        buckets.sample_types.reserve(rn as usize);
        buckets.sample_offs.reserve(rn as usize);
        for k in 0..rn {
            buckets.sample_types.push(row.types[k as usize]);
            buckets.sample_offs.push(row.offsets[k as usize]);
        }
        buckets.groups[gi as usize].rec_off = off as u32;
        buckets.groups[gi as usize].rec_len = rn as u32;
        buckets.groups[gi as usize].rec_cap = rn as u32;
    }
    if vn == 0 {
        buckets.groups[gi as usize].val_len = 0;
        Ok(())
    } else if vn <= buckets.groups[gi as usize].val_cap as u64 {
        let off = buckets.groups[gi as usize].val_off as u64;
        for k in 0..vn {
            buckets.sample_vals[(off + k) as usize] = row.values[k as usize];
        }
        buckets.groups[gi as usize].val_len = vn as u32;
        Ok(())
    } else {
        buckets.dead_sample_vals += buckets.groups[gi as usize].val_cap as u64;
        buckets.groups[gi as usize].val_len = 0;
        buckets.groups[gi as usize].val_cap = 0;
        let used = buckets.sample_vals.len() as u64;
        if used > 4096
            && (buckets.dead_sample_vals * 2 > used || used * 24 > buckets.retained * 2 + 65536)
        {
            compact_sample_vals(buckets);
        } else if used > u32::MAX as u64 - vn {
            compact_sample_vals(buckets);
        }
        let off = buckets.sample_vals.len() as u64;
        buckets.sample_vals.reserve(vn as usize);
        for k in 0..vn {
            buckets.sample_vals.push(row.values[k as usize]);
        }
        buckets.groups[gi as usize].val_off = off as u32;
        buckets.groups[gi as usize].val_len = vn as u32;
        buckets.groups[gi as usize].val_cap = vn as u32;
        Ok(())
    }
}

pub fn is_last_minmax_agg(q: &Query, at: u64) -> bool {
    for j in (at + 1)..q.agg_args.len() as u64 {
        if matches!(q.agg_args[j as usize].func, Aggregate::Min | Aggregate::Max) {
            return false;
        }
    }
    true
}

#[inline(always)]
pub fn key_col_index(cols: [u32; 8], count: u64, ci: u32) -> i64 {
    for k in 0..count {
        if cols[k as usize] == ci {
            return k as i64;
        }
    }
    -1
}
