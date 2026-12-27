//! `apps/bawk2/value.blood`.
use crate::*;

pub const STR_CONST_BIT: u32 = 0x8000_0000;

pub const STR_MAX_DYN_ID: u32 = 0x7fff_ffff;

pub const STR_EMPTY: StrId = StrId { raw: 0x8000_0000 };

pub const STR_POOL_MAX_REUSE_CAP: u64 = 65_536;

pub const I53_MAX: i64 = 9_007_199_254_740_992;

pub const I53_MIN: i64 = -9_007_199_254_740_992;

// Mirror of `ValTag` declaration-order tags in `defs.blood` so hot tag checks
// compile to immediate compares instead of out-of-line derived `bytecode_tag` calls.
pub(crate) const VAL_TAG_UNINIT: u8 = 0;

pub(crate) const VAL_TAG_INT: u8 = 1;

pub(crate) const VAL_TAG_FLOAT: u8 = 2;

pub(crate) const VAL_TAG_STR: u8 = 3;

pub(crate) const VAL_TAG_STRNUM: u8 = 4;

pub(crate) const VAL_TAG_REC_SPAN: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrId {
pub raw: u32,
}
rt::shown_piece!(StrId);
impl std::fmt::Display for StrId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "StrId {{ raw: {} }}", self.raw)
}
}

impl StrId {
#[inline(always)]
pub fn is_const(self) -> bool {
(self.raw & STR_CONST_BIT) != 0
}
}

impl StrId {
#[inline(always)]
pub fn is_dyn(self) -> bool {
(self.raw & STR_CONST_BIT) == 0
}
}

impl StrId {
#[inline(always)]
pub fn index(self) -> u64 {
(self.raw & STR_MAX_DYN_ID) as u64
}
}

impl StrId {
#[inline(always)]
pub fn from_const(idx: u32) -> StrId {
StrId { raw: idx | STR_CONST_BIT }
}
}

impl StrId {
#[inline(always)]
pub fn from_dyn(idx: u32) -> StrId {
StrId { raw: idx & STR_MAX_DYN_ID }
}
}

/// 16-byte `Copy` tagged AWK value (8-byte aligned; 4 per 64 B cache line).
/// - `Int`:     `payload` = `i64` bits in `[I53_MIN, I53_MAX]`, never `-0.0`.
/// - `Float`:   `payload` = `f64.to_bits()` (including `-0.0`, `NaN`, infinities, `|x| > 2^53`).
/// - `Str`:     `id` = `StrId.raw`; `payload` = `0`.
/// - `Strnum`:  `id` = `StrId.raw`; `payload` = parsed `f64.to_bits()`.
/// - `RecSpan`: `id` = field index (`0` = `$0`, `1..=NF` = `$k`); `payload` = `rec_gen`.
///              Ephemeral vreg-only; must be pinned via `pin_slot` (in `record.blood`) before escaping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Val {
pub tag: u8,
pub flags: u8,
pub aux: u16,
pub id: u32,
pub payload: u64,
}

impl Val {
#[inline(always)]
pub fn uninit() -> Val {
Val { tag: VAL_TAG_UNINIT, flags: 0, aux: 0, id: 0, payload: 0 }
}
}

impl Val {
#[inline(always)]
pub fn int(x: i64) -> Val {
Val { tag: VAL_TAG_INT, flags: 0, aux: 0, id: 0, payload: x as u64 }
}
}

impl Val {
#[inline(always)]
pub fn float(x: f64) -> Val {
Val { tag: VAL_TAG_FLOAT, flags: 0, aux: 0, id: 0, payload: x.to_bits() }
}
}

impl Val {
#[inline(always)]
pub fn num(x: f64) -> Val {
if x.to_bits() != (1u64 << 63) && x >= -9_007_199_254_740_992.0 && x <= 9_007_199_254_740_992.0 {
let xi: i64 = x as i64;
if xi as f64 == x {
return Val::int(xi);
}
}
Val::float(x)
}
}

impl Val {
#[inline(always)]
pub fn str_val(id: StrId) -> Val {
Val { tag: VAL_TAG_STR, flags: 0, aux: 0, id: id.raw, payload: 0 }
}
}

impl Val {
#[inline(always)]
pub fn strnum(id: StrId, x: f64) -> Val {
Val { tag: VAL_TAG_STRNUM, flags: 0, aux: 0, id: id.raw, payload: x.to_bits() }
}
}

impl Val {
#[inline(always)]
pub fn rec_span(field_idx: u32, rec_gen: u64) -> Val {
Val { tag: VAL_TAG_REC_SPAN, flags: 0, aux: 0, id: field_idx, payload: rec_gen }
}
}

impl Val {
#[inline(always)]
pub fn is_uninit(self) -> bool {
self.tag == VAL_TAG_UNINIT
}
}

impl Val {
#[inline(always)]
pub fn is_int(self) -> bool {
self.tag == VAL_TAG_INT
}
}

impl Val {
#[inline(always)]
pub fn is_float(self) -> bool {
self.tag == VAL_TAG_FLOAT
}
}

impl Val {
#[inline(always)]
pub fn is_numeric_only(self) -> bool {
self.tag == VAL_TAG_INT || self.tag == VAL_TAG_FLOAT
}
}

impl Val {
#[inline(always)]
pub fn is_str(self) -> bool {
self.tag == VAL_TAG_STR
}
}

impl Val {
#[inline(always)]
pub fn is_strnum(self) -> bool {
self.tag == VAL_TAG_STRNUM
}
}

impl Val {
#[inline(always)]
pub fn is_rec_span(self) -> bool {
self.tag == VAL_TAG_REC_SPAN
}
}

impl Val {
#[inline(always)]
pub fn has_str_id(self) -> bool {
self.tag == VAL_TAG_STR || self.tag == VAL_TAG_STRNUM
}
}

impl Val {
#[inline(always)]
pub fn str_id(self) -> StrId {
StrId { raw: self.id }
}
}

impl Val {
#[inline(always)]
pub fn as_i64(self) -> i64 {
self.payload as i64
}
}

impl Val {
#[inline(always)]
pub fn as_f64(self) -> f64 {
if self.tag == VAL_TAG_INT {
self.payload as i64 as f64
} else if self.tag == VAL_TAG_FLOAT || self.tag == VAL_TAG_STRNUM {
f64::from_bits(self.payload)
} else {
0.0
}
}
}

impl Val {
#[inline(always)]
pub fn rec_gen(self) -> u64 {
self.payload
}
}

/// Exact IEEE-754 sign-bit negation so `-0.0` remains distinct from `+0.0`.
#[inline(always)]
pub fn neg_f64(n: f64) -> f64 {
f64::from_bits(n.to_bits() ^ (1u64 << 63))
}

/// Computes keyed 64-bit SipHash-1-3 over `key`, using `hash13_le` for keys `<= 8` bytes.
/// Maps `0` to `1` so `0` acts as the uncomputed sentinel in `StrPool.hashes`.
#[inline(always)]
pub fn awk_hash_key(key: &[u8], sip: SipKey) -> u64 {
let n: u64 = key.len() as u64;
let h: u64 = if n <= 8 {
let w: u64 = if n == 8 {
load_u64_le(key, 0)
} else if n >= 4 {
let lo: u64 = load_u32_le(key, 0) as u64;
let hi: u64 = load_u32_le(key, n.wrapping_sub(4)) as u64;
lo | hi.wrapping_shl((n.wrapping_sub(4) << 3) as u32)
} else if n == 0 {
0
} else {
let mid: u64 = n >> 1;
let last: u64 = n.wrapping_sub(1);
key[0] as u64 | (key[mid as usize] as u64).wrapping_shl((mid << 3) as u32) | (key[last as usize] as u64).wrapping_shl((last << 3) as u32)
};
sip.hash13_le(w, n)
} else {
sip.hash13(key)
};
if h == 0 {
1
} else {
h
}
}

#[derive(Debug)]
pub struct StrBuf {
pub bytes: Bytes,
}

/// Explicit, single-threaded, zero-hidden-RC string pool owned by `Vm`.
#[derive(Debug)]
pub struct StrPool {
pub bufs: Vec<StrBuf>,
pub refs: Vec<u32>,
pub hashes: Vec<u64>,
pub free_ids: Vec<u32>,
pub(crate) free_cap: u64,
pub immortal_count: u64,
pub scratch: Bytes,
pub sip_tag: u64,
}

impl StrPool {
pub fn new() -> StrPool {
StrPool { bufs: Vec::new(), refs: Vec::new(), hashes: Vec::new(), free_ids: Vec::new(), free_cap: 0, immortal_count: 0, scratch: Bytes::new(), sip_tag: 0 }
}
}

impl StrPool {
/// Keeps `free_ids` capacity >= `need` (geometrically) while `free_ids` is empty so
/// `StrPool.release` can push freed slots without allocating (e.g. on zero-allocation paths).
pub(crate) fn ensure_free_cap(&mut self, need: u64) {
if need <= self.free_cap {
return;
}
let mut want: u64 = if self.free_cap == 0 {
16
} else {
self.free_cap
};
while want < need {
want = want * 2;
}
buf_reserve(&mut self.free_ids, want);
self.free_cap = want;
}
}

impl StrPool {
/// Returns the lazy cached SipHash-1-3 for dynamic `id` under `sip` (tagged by `seed_tag`).
/// Invalidates all cached hashes if `seed_tag` changes.
#[inline(always)]
pub fn hash_dyn(&mut self, id: StrId, sip: SipKey, seed_tag: u64) -> u64 {
let idx: u64 = id.index();
if self.sip_tag == seed_tag {
let cached: u64 = self.hashes[idx as usize];
if cached != 0 {
return cached;
}
} else {
for hashe in self.hashes.iter_mut() {
*hashe = 0;
}
self.sip_tag = seed_tag;
}
let h: u64 = awk_hash_key(&self.bufs[idx as usize].bytes, sip);
self.hashes[idx as usize] = h;
h
}
}

impl StrPool {
pub(crate) fn release_zero(&mut self, idx: u64) {
self.hashes[idx as usize] = 0;
if (self.bufs[idx as usize].bytes.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
self.bufs[idx as usize].bytes.clear();
} else {
let _ = std::mem::replace(&mut self.bufs[idx as usize].bytes, Bytes::new());
}
self.free_ids.push(idx as u32);
}
}

impl StrPool {
#[inline(always)]
pub fn retain(&mut self, id: StrId) {
if id.is_const() {
return;
}
let idx: u64 = id.index();
let rc: u32 = self.refs[idx as usize];
if rc == u32::MAX {
return;
}
if rc == u32::MAX - 1 {
self.refs[idx as usize] = u32::MAX;
self.immortal_count += 1;
} else {
self.refs[idx as usize] = rc + 1;
}
}
}

impl StrPool {
#[inline(always)]
pub fn release(&mut self, id: StrId) {
if id.is_const() {
return;
}
let idx: u64 = id.index();
let rc: u32 = self.refs[idx as usize];
if rc == 0 || rc == u32::MAX {
return;
}
let next: u32 = rc - 1;
self.refs[idx as usize] = next;
if next == 0 {
self.release_zero(idx);
}
}
}

impl StrPool {
/// Allocates a dynamic slot initialized from an owned `Bytes` buffer (`refs = 1`).
pub fn alloc_owned(&mut self, b: Bytes) -> Result<StrId, RuntimeError> {
if b.is_empty() {
return Ok(STR_EMPTY);
}
if b.len() as u64 > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
let reused: Option<u32> = self.free_ids.pop().ok_or(NotFound {}).ok();
match reused {
Some(slot) => {
let idx: u64 = slot as u64;
let _ = std::mem::replace(&mut self.bufs[idx as usize].bytes, b);
self.refs[idx as usize] = 1;
self.hashes[idx as usize] = 0;
Ok(StrId::from_dyn(slot))
},
None => {
let len: u64 = self.bufs.len() as u64;
if len >= STR_MAX_DYN_ID as u64 {
return Err(RuntimeError { msg: Str::lit("string pool exhausted"), safe: false });
}
self.ensure_free_cap(len + 1);
self.bufs.push(StrBuf { bytes: b });
self.refs.push(1);
self.hashes.push(0);
Ok(StrId::from_dyn(len as u32))
},
}
}
}

pub(crate) const STR_POOL_MIN_CAP: u64 = 64;

/// Returns `true` when swapping a buffer of `(cap, len)` into a live `StrPool` slot would pin
/// excess heap: `len <= cap / 2` above `STR_POOL_MIN_CAP`, or `cap > STR_POOL_MAX_REUSE_CAP`
/// when `len <= STR_POOL_MAX_REUSE_CAP`.
#[inline]
pub(crate) fn str_buffer_is_oversized(cap: u64, len: u64) -> bool {
cap > STR_POOL_MIN_CAP && (len <= cap / 2 || (cap > STR_POOL_MAX_REUSE_CAP && len <= STR_POOL_MAX_REUSE_CAP))
}

impl StrPool {
/// Pops a free slot and marks it live (`refs = 1`, `hash = 0`). Requires `p.free_ids.len() > 0`.
#[inline]
pub(crate) fn claim_free_slot(&mut self) -> u32 {
let slot: u32 = self.free_ids.pop().ok_or(NotFound {}).unwrap_or(0);
let idx: u64 = slot as u64;
self.refs[idx as usize] = 1;
self.hashes[idx as usize] = 0;
slot
}
}

impl StrPool {
/// Fast non-failing allocation from `free_ids` (or `STR_EMPTY`).
#[inline]
pub fn alloc_reuse_fast(&mut self, bytes: &[u8]) -> Option<StrId> {
if bytes.is_empty() {
return Some(STR_EMPTY);
}
if bytes.len() as u64 > MAX_STR_BYTES || self.free_ids.is_empty() {
return None;
}
let slot: u32 = self.claim_free_slot();
let idx: u64 = slot as u64;
self.bufs[idx as usize].bytes.clear();
rt::push_bytes(&mut self.bufs[idx as usize].bytes, bytes);
Some(StrId::from_dyn(slot))
}
}

impl StrPool {
/// Non-failing, non-growing swap of `buf` into a pooled free slot.
/// When `buf` is empty, returns `.Some(STR_EMPTY)` and leaves `buf` untouched.
/// For non-empty `buf`, returns `.None` when `buf` exceeds `MAX_STR_BYTES`, is oversized
/// for its length, or `free_ids` is empty; otherwise swaps `buf` with a cleared pooled
/// buffer (`cap <= STR_POOL_MAX_REUSE_CAP`) and returns its `StrId`.
#[inline]
pub fn try_alloc_swap(&mut self, buf: &mut Bytes) -> Option<StrId> {
let len: u64 = buf.len() as u64;
if len == 0 {
return Some(STR_EMPTY);
}
if len > MAX_STR_BYTES || str_buffer_is_oversized(buf.capacity() as u64, len) || self.free_ids.is_empty() {
return None;
}
let slot: u32 = self.claim_free_slot();
std::mem::swap(&mut self.bufs[slot as u64 as usize].bytes, buf);
Some(StrId::from_dyn(slot))
}
}

impl StrPool {
/// Allocates a dynamic slot containing a copy of `bytes` (`refs = 1`), reusing pooled capacity when possible.
pub fn alloc_bytes(&mut self, bytes: &[u8]) -> Result<StrId, RuntimeError> {
if let Some(sid) = self.alloc_reuse_fast(bytes) {
return Ok(sid);
}
if bytes.len() as u64 > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
match None {
Some(slot) => Ok(StrId::from_dyn(slot)),
None => {
let len: u64 = self.bufs.len() as u64;
if len >= STR_MAX_DYN_ID as u64 {
return Err(RuntimeError { msg: Str::lit("string pool exhausted"), safe: false });
}
let cap: u64 = if (bytes.len() as u64) < STR_POOL_MIN_CAP {
STR_POOL_MIN_CAP
} else {
bytes.len() as u64
};
let mut b: Bytes = Bytes::with_capacity(cap as usize);
rt::push_bytes(&mut b, bytes);
self.ensure_free_cap(len + 1);
self.bufs.push(StrBuf { bytes: b });
self.refs.push(1);
self.hashes.push(0);
Ok(StrId::from_dyn(len as u32))
},
}
}
}

impl StrPool {
/// Replaces owned `old` with `bytes`, overwriting the slot in place when `old` is dynamic
/// with `refs == 1` (invalidating its cached hash). On `RuntimeError`, `old` stays owned by caller.
pub fn replace_bytes(&mut self, old: StrId, bytes: &[u8]) -> Result<StrId, RuntimeError> {
if bytes.is_empty() {
if old.is_dyn() {
self.release(old);
}
return Ok(STR_EMPTY);
}
if bytes.len() as u64 > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
if old.is_dyn() {
let idx: u64 = old.index();
if self.refs[idx as usize] == 1 {
if self.bufs[idx as usize].bytes.capacity() as u64 > STR_POOL_MAX_REUSE_CAP && (bytes.len() as u64) <= STR_POOL_MAX_REUSE_CAP {
let mut nb: Bytes = Bytes::with_capacity(bytes.len());
rt::push_bytes(&mut nb, bytes);
let _ = std::mem::replace(&mut self.bufs[idx as usize].bytes, nb);
} else {
self.bufs[idx as usize].bytes.clear();
rt::push_bytes(&mut self.bufs[idx as usize].bytes, bytes);
}
self.hashes[idx as usize] = 0;
return Ok(old);
}
}
let nid: StrId = self.alloc_bytes(bytes)?;
if old.is_dyn() {
self.release(old);
}
Ok(nid)
}
}

#[inline]
pub fn const_str_slice<'a>(consts: &'a [u8], spans: &'a [ByteSpan], id: StrId) -> &'a [u8] {
let idx: u64 = id.index();
if idx >= spans.len() as u64 {
return b"";
}
let sp: ByteSpan = spans[idx as usize];
let lo: u64 = sp.off as u64;
let hi: u64 = lo + sp.len as u64;
&consts[lo as usize..hi as usize]
}

impl StrPool {
#[inline]
pub fn len_of(&self, spans: &[ByteSpan], id: StrId) -> u64 {
if id.is_const() {
let idx: u64 = id.index();
if idx >= spans.len() as u64 {
0
} else {
spans[idx as usize].len as u64
}
} else {
self.bufs[id.index() as usize].bytes.len() as u64
}
}
}

impl StrPool {
#[inline]
pub fn dyn_slice(&self, id: StrId) -> &[u8] {
&self.bufs[id.index() as usize].bytes
}
}

impl StrPool {
/// Copies the bytes referenced by `id` into `out`.
pub fn push_id_into(&self, consts: &[u8], spans: &[ByteSpan], id: StrId, out: &mut Bytes) {
if id.is_const() {
rt::push_bytes(out, const_str_slice(consts, spans, id));
} else {
rt::push_bytes(out, &self.bufs[id.index() as usize].bytes);
}
}
}

impl StrPool {
/// Borrow-safe ID-based concatenation.
/// - Fast in-place branch runs when `lhs` is dynamic, `lhs_bytes_opt` is `None`, `consume_lhs` is true,
///   `refs[lhs_id] == 1`, and `rhs` is not the same `StrId` (uses `std.mem.replace` to avoid simultaneous borrow).
/// - Fork branch runs when shared, const, `!consume_lhs`, `lhs_bytes_opt` is `Some`, or `lhs_id == rhs_id`.
/// - On `RuntimeError`, releases `lhs_id` iff `consume_lhs` is true and `lhs_bytes_opt` is `None`.
///   Callers MUST call `move_slot(mut dst)` before invoking `concat_ids(..., consume_lhs: true)`.
pub fn concat_ids(&mut self, consts: &[u8], spans: &[ByteSpan], lhs_bytes_opt: Option<&[u8]>, rhs_bytes_opt: Option<&[u8]>, lhs_id: StrId, rhs_id: StrId, consume_lhs: bool) -> Result<StrId, RuntimeError> {
let owns_lhs_dyn: bool = consume_lhs && matches!(lhs_bytes_opt, None) && lhs_id.is_dyn();
let lhs_len: u64 = match lhs_bytes_opt {
Some(lb) => lb.len() as u64,
None => self.len_of(spans, lhs_id),
};
let rhs_len: u64 = match rhs_bytes_opt {
Some(rb) => rb.len() as u64,
None => self.len_of(spans, rhs_id),
};
if rhs_len > MAX_STR_BYTES || lhs_len > MAX_STR_BYTES - rhs_len {
if owns_lhs_dyn {
self.release(lhs_id);
}
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
let total: u64 = lhs_len + rhs_len;
if total == 0 {
if owns_lhs_dyn {
self.release(lhs_id);
}
return Ok(STR_EMPTY);
}
let same_dyn: bool = matches!(lhs_bytes_opt, None) && matches!(rhs_bytes_opt, None) && lhs_id == rhs_id;
if owns_lhs_dyn && self.refs[lhs_id.index() as usize] == 1 && !same_dyn {
if rhs_len == 0 {
return Ok(lhs_id);
}
let lidx: u64 = lhs_id.index();
self.hashes[lidx as usize] = 0;
match rhs_bytes_opt {
Some(rb) => rt::push_bytes(&mut self.bufs[lidx as usize].bytes, rb),
None => if rhs_id.is_const() {
rt::push_bytes(&mut self.bufs[lidx as usize].bytes, const_str_slice(consts, spans, rhs_id));
} else {
let ridx: u64 = rhs_id.index();
let rhs_buf: Bytes = std::mem::replace(&mut self.bufs[ridx as usize].bytes, Bytes::new());
rt::push_bytes(&mut self.bufs[lidx as usize].bytes, &rhs_buf);
let _ = std::mem::replace(&mut self.bufs[ridx as usize].bytes, rhs_buf);
},
}
return Ok(lhs_id);
}
if rhs_len == 0 && owns_lhs_dyn {
return Ok(lhs_id);
}
if !self.free_ids.is_empty() {
let slot: u32 = self.free_ids.pop().ok_or(NotFound {}).unwrap_or(0);
let idx: u64 = slot as u64;
self.bufs[idx as usize].bytes.clear();
if !owns_lhs_dyn && (matches!(lhs_bytes_opt, Some(_)) || lhs_id.is_const()) && (matches!(rhs_bytes_opt, Some(_)) || rhs_id.is_const()) {
bytes_reserve(&mut self.bufs[idx as usize].bytes, total);
let lb = match lhs_bytes_opt {
Some(s) => s,
None => const_str_slice(consts, spans, lhs_id),
};
let rb = match rhs_bytes_opt {
Some(s) => s,
None => const_str_slice(consts, spans, rhs_id),
};
if !lb.is_empty() {
rt::push_bytes(&mut self.bufs[idx as usize].bytes, lb);
}
if !rb.is_empty() {
rt::push_bytes(&mut self.bufs[idx as usize].bytes, rb);
}
} else {
let mut sc: Bytes = std::mem::replace(&mut self.scratch, Bytes::new());
sc.clear();
bytes_reserve(&mut sc, total);
match lhs_bytes_opt {
Some(lb) => rt::push_bytes(&mut sc, lb),
None => self.push_id_into(consts, spans, lhs_id, &mut sc),
}
match rhs_bytes_opt {
Some(rb) => rt::push_bytes(&mut sc, rb),
None => self.push_id_into(consts, spans, rhs_id, &mut sc),
}
rt::push_bytes(&mut self.bufs[idx as usize].bytes, &sc);
if (sc.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut self.scratch, sc);
}
if owns_lhs_dyn {
self.release(lhs_id);
}
}
self.refs[idx as usize] = 1;
self.hashes[idx as usize] = 0;
return Ok(StrId::from_dyn(slot));
}
let doubled: u64 = if total > MAX_STR_BYTES / 2 {
MAX_STR_BYTES
} else {
total * 2
};
let cap: u64 = if doubled < 64 {
64
} else {
doubled
};
let mut tmp: Bytes = Bytes::with_capacity(cap as usize);
match lhs_bytes_opt {
Some(lb) => rt::push_bytes(&mut tmp, lb),
None => self.push_id_into(consts, spans, lhs_id, &mut tmp),
}
match rhs_bytes_opt {
Some(rb) => rt::push_bytes(&mut tmp, rb),
None => self.push_id_into(consts, spans, rhs_id, &mut tmp),
}
let new_id: StrId = match self.alloc_owned(tmp) { Ok(v) => v, Err(RuntimeError { msg, safe }) => {
if owns_lhs_dyn {
self.release(lhs_id);
}
return Err(RuntimeError { msg, safe });
}, };
if owns_lhs_dyn {
self.release(lhs_id);
}
Ok(new_id)
}
}

/// Mandatory slot primitive: duplicates `src`, retaining its `StrId` iff `src.has_str_id()`.
#[inline(always)]
pub fn copy_slot(pool: &mut StrPool, src: Val) -> Val {
if src.has_str_id() && src.str_id().is_dyn() {
pool.retain(src.str_id());
}
src
}

/// Mandatory slot primitive: moves `slot` out and writes `Val.uninit()` (zero retain/release).
#[inline(always)]
pub fn move_slot(slot: &mut Val) -> Val {
let old: Val = *slot;
*slot = Val::uninit();
old
}

/// Mandatory slot primitive: stores an already-owned `new_val` into `dst` and releases old `dst`.
/// Callers copying a live source must call `copy_slot` first so self-assignment is safe.
#[inline(always)]
pub fn replace_slot(pool: &mut StrPool, dst: &mut Val, new_val: Val) {
let old: Val = *dst;
*dst = new_val;
if old.has_str_id() && old.str_id().is_dyn() {
pool.release(old.str_id());
}
}

/// Mandatory slot primitive: releases any string held by `slot` and resets it to `Val.uninit()`.
#[inline(always)]
pub fn drop_slot(pool: &mut StrPool, slot: &mut Val) {
replace_slot(pool, slot, Val::uninit());
}

/// Classifies `bytes` as `Strnum` (returning `(true, f64.to_bits())`) or plain `Str` (`(false, 0)`).
#[inline(always)]
pub fn parse_strnum_bits(bytes: &[u8]) -> (bool, u64) {
if bytes.is_empty() || bytes[0] > b'9' {
return (false, 0);
}
let np: NumParse = parse_awk_num_bytes(bytes);
if np.is_strnum {
(true, np.val.to_bits())
} else {
(false, 0)
}
}

/// Materializes raw bytes into an owned `Str` or `Strnum` `Val` in `pool`.
/// Record-aware `pin_slot` lives in `record.blood` so `value.blood` stays acyclic.
pub fn materialize_bytes(pool: &mut StrPool, bytes: &[u8], is_strnum: bool) -> Result<Val, RuntimeError> {
if is_strnum {
let np: NumParse = parse_awk_num_bytes(bytes);
let id: StrId = pool.alloc_bytes(bytes)?;
if np.is_strnum {
Ok(Val::strnum(id, np.val))
} else {
Ok(Val::str_val(id))
}
} else {
let id: StrId = pool.alloc_bytes(bytes)?;
Ok(Val::str_val(id))
}
}

/// Lightweight formatting argument passed into `fmt.blood` without exposing `Vm`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FmtArg {
Int(i64),
Float(f64),
StrId(StrId),
RecSpan { lo: u64, hi: u64 },
Uninit,
}

/// POSIX AWK boolean truthiness (`NaN` is truthy; `Uninit` is false; `Str` is non-empty).
#[inline]
pub fn val_to_bool(v: Val, pool: &StrPool, spans: &[ByteSpan]) -> bool {
if v.is_uninit() {
return false;
}
if v.is_int() {
return v.as_i64() != 0;
}
if v.is_float() || v.is_strnum() {
return !(v.as_f64() == 0.0);
}
if v.is_str() {
return pool.len_of(spans, v.str_id()) > 0;
}
false
}

/// POSIX AWK numeric coercion (`+v`).
pub fn val_to_num(v: Val, pool: &StrPool, consts: &[u8], spans: &[ByteSpan]) -> f64 {
if v.is_int() || v.is_float() || v.is_strnum() {
return v.as_f64();
}
if v.is_str() {
let id: StrId = v.str_id();
if id.is_const() {
return parse_prefix_f64(const_str_slice(consts, spans, id));
}
return parse_prefix_f64(pool.dyn_slice(id));
}
0.0
}

/// Appends the string form of `v` into `out` under `fmt` (`CONVFMT`/`OFMT`).
pub fn write_val_str_into(v: Val, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], out: &mut Bytes, fmt: &[u8], enc: Encoding) {
if v.is_uninit() || v.is_rec_span() {
return;
}
if v.is_int() {
fmt_i64_into(out, v.as_i64());
return;
}
if v.is_float() {
format_awk_num_into(out, v.as_f64(), fmt, enc);
return;
}
pool.push_id_into(consts, spans, v.str_id(), out);
}

#[inline]
pub fn eval_float_rel(op: RelOp, a: f64, b: f64) -> bool {
match op {
RelOp::Eq => a == b,
RelOp::Ne => a != b,
RelOp::Lt => a < b,
RelOp::Le => a <= b,
RelOp::Gt => a > b,
RelOp::Ge => a >= b,
}
}

#[inline]
pub fn eval_ord_rel(op: RelOp, ord: i32) -> bool {
match op {
RelOp::Eq => ord == 0,
RelOp::Ne => ord != 0,
RelOp::Lt => ord < 0,
RelOp::Le => ord <= 0,
RelOp::Gt => ord > 0,
RelOp::Ge => ord >= 0,
}
}

#[inline]
pub fn cmp_byte_slices(a: &[u8], b: &[u8]) -> i32 {
match rt::bytes::cmp(a, b) {
Ordering::Less => -1,
Ordering::Equal => 0,
Ordering::Greater => 1,
}
}

/// Byte comparison using exact `std.bytes.eq` for `==`/`!=` (POSIX.1-2024 Defect 1070).
#[inline]
pub fn eval_rel_bytes(op: RelOp, a: &[u8], b: &[u8]) -> bool {
match op {
RelOp::Eq => rt::bytes::eq(a, b),
RelOp::Ne => !rt::bytes::eq(a, b),
RelOp::Lt | RelOp::Le | RelOp::Gt | RelOp::Ge => eval_ord_rel(op, cmp_byte_slices(a, b)),
}
}

#[inline]
pub(crate) fn val_str_slice<'a>(v: Val, pool: &'a StrPool, consts: &'a [u8], spans: &'a [ByteSpan]) -> &'a [u8] {
if v.str_id().is_const() {
const_str_slice(consts, spans, v.str_id())
} else {
pool.dyn_slice(v.str_id())
}
}

/// Formats `x` in base 10 at the end of `buf`, returning the starting byte index (`buf[start..24]`).
#[inline(always)]
pub fn fmt_i64_stack(x: i64, buf: &mut [u8; 24]) -> u64 {
let neg: bool = x < 0;
let mut u: u64 = if neg {
0u64.wrapping_sub(x as u64)
} else {
x as u64
};
let mut i: u64 = 24;
if u == 0 {
i = i.wrapping_sub(1);
buf[i as usize] = b'0';
} else {
while u > 0 {
i = i.wrapping_sub(1);
buf[i as usize] = 48u64.wrapping_add((u % 10)) as u8;
u = u / 10;
}
}
if neg {
i = i.wrapping_sub(1);
buf[i as usize] = b'-';
}
i
}

/// Full POSIX AWK relational comparison on materialized (non-`RecSpan`) values, reusing `scratch`
/// when formatting a mixed-type `Float` against a string (`Int` formats on the stack).
pub fn eval_rel_vals_scratch(op: RelOp, a: Val, b: Val, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], convfmt: &[u8], enc: Encoding, scratch: &mut Bytes) -> bool {
if !a.is_str() && !b.is_str() {
return eval_float_rel(op, a.as_f64(), b.as_f64());
}
if a.has_str_id() && b.has_str_id() && a.str_id() == b.str_id() {
return eval_ord_rel(op, 0);
}
if !a.is_numeric_only() && !b.is_numeric_only() {
let ba: &[u8] = if a.is_uninit() {
b""
} else {
val_str_slice(a, pool, consts, spans)
};
let bb: &[u8] = if b.is_uninit() {
b""
} else {
val_str_slice(b, pool, consts, spans)
};
return eval_rel_bytes(op, ba, bb);
}
if a.is_numeric_only() {
let bb: &[u8] = if b.is_uninit() {
b""
} else {
val_str_slice(b, pool, consts, spans)
};
if a.is_int() {
let mut ibuf: [u8; 24] = [0u8; 24];
let st: u64 = fmt_i64_stack(a.as_i64(), &mut ibuf);
return eval_rel_bytes(op, &ibuf[st as usize..24], bb);
}
scratch.clear();
format_awk_num_into(scratch, a.as_f64(), convfmt, enc);
return eval_rel_bytes(op, scratch, bb);
}
let ba: &[u8] = if a.is_uninit() {
b""
} else {
val_str_slice(a, pool, consts, spans)
};
if b.is_int() {
let mut ibuf: [u8; 24] = [0u8; 24];
let st: u64 = fmt_i64_stack(b.as_i64(), &mut ibuf);
return eval_rel_bytes(op, ba, &ibuf[st as usize..24]);
}
scratch.clear();
format_awk_num_into(scratch, b.as_f64(), convfmt, enc);
eval_rel_bytes(op, ba, scratch)
}

/// Berkeley `random()` generator for AWK `rand()` (`[0, 1)`) and `srand([seed])`.
#[derive(Clone, Copy, Debug)]
pub struct RandState {
pub seed: i64,
pub(crate) r: [u32; 34],
pub(crate) index: u32,
}

impl RandState {
pub fn with_seed(seed: i64) -> RandState {
let mut r: [u32; 34] = [0u32; 34];
let seed_u32: u32 = if seed <= 0 {
0
} else {
seed as u32
};
let mut x: i64 = seed_u32 as i64;
if x >= 2147483648 {
x = x.wrapping_sub(4294967296);
}
r[0] = x as u32;
for i in 1u64..31 {
if x == 0 {
x = 123459876;
}
let hi: i64 = x / 127773;
let lo: i64 = x % 127773;
x = 16807i64.wrapping_mul(lo).wrapping_sub(2836i64.wrapping_mul(hi));
if x < 0 {
x = x.wrapping_add(2147483647);
}
r[i as usize] = x as u32;
}
r[31] = r[0];
r[32] = r[1];
r[33] = r[2];
for i in 34u64..344 {
let idx: u64 = i % 34;
r[idx as usize] = r[(idx.wrapping_add(31) % 34) as usize].wrapping_add(r[(idx.wrapping_add(3) % 34) as usize]);
}
RandState { seed, r, index: 344 }
}
}

impl RandState {
pub fn new() -> RandState {
RandState::with_seed(1)
}
}

impl RandState {
pub fn srand(&mut self, new_seed: i64) -> i64 {
let prev: i64 = self.seed;
let fresh: RandState = RandState::with_seed(new_seed);
self.seed = new_seed;
self.r = fresh.r;
self.index = 344;
prev
}
}

impl RandState {
pub fn next_u32(&mut self) -> u32 {
let i: u64 = (self.index % 34) as u64;
self.r[i as usize] = self.r[(i.wrapping_add(31) % 34) as usize].wrapping_add(self.r[(i.wrapping_add(3) % 34) as usize]);
self.index = self.index.wrapping_add(1);
self.r[i as usize] >> 1
}
}

impl RandState {
pub fn next_f64(&mut self) -> f64 {
self.next_u32() as f64 / 2147483648.0
}
}
