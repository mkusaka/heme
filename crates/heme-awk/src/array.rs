//! `apps/bawk2/array.blood`.
use crate::*;

pub const ARR_TAG_DEAD: u8 = 0;

pub const ARR_TAG_UNINIT: u8 = 1;

pub const ARR_TAG_INT: u8 = 2;

pub const ARR_TAG_FLOAT: u8 = 3;

pub const ARR_TAG_STR: u8 = 4;

pub const ARR_TAG_STRNUM: u8 = 5;

pub const ARR_PAGE_SHIFT: u64 = 16;

pub const ARR_PAGE_SIZE: u64 = 65_536;

pub const ARR_SLOT_EMPTY: u32 = 0;

pub const ARR_SLOT_TOMB: u32 = 0xffff_ffff;

pub(crate) const ARR_PAGE_MASK: u64 = 0xffff;

pub(crate) const ARR_KEY_CHUNK_CAP: u64 = 1_048_576;

pub(crate) const ARR_MIN_SLOTS: u64 = 16;

pub(crate) const ARR_RETAIN_MAX_SLOTS: u64 = 65_536;

pub(crate) const ARR_COMPACT_SLACK: u64 = 64;

/// 1-byte `ctrl` slot tags paired 1:1 with `slots` (`0x80 | h7` = occupied).
pub(crate) const CTRL_EMPTY: u8 = 0x00;

pub(crate) const CTRL_TOMB: u8 = 0x01;

pub(crate) const CTRL_FULL_BIT: u8 = 0x80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrKey {
pub hash_hi: u32,
pub chunk_id: u32,
pub chunk_off: u32,
pub key_len: u32,
}

#[derive(Debug)]
pub struct AwkArray {
pub key_chunks: Vec<Bytes>,
pub key_pages: Vec<Vec<ArrKey>>,
pub payload_pages: Vec<Vec<u64>>,
pub tag_pages: Vec<Vec<u8>>,
pub str_id_pages: Vec<Vec<StrId>>,
pub slots: Vec<u32>,
pub entry_count: u64,
pub live_count: u64,
pub used_slots: u64,
pub active_iters: u32,
pub clear_epoch: u64,
pub split_keys: bool,
pub has_last: bool,
pub last_hash: u64,
pub last_idx: u64,
pub(crate) ctrl: Vec<u8>,
pub(crate) sip_cache: Option<SipKey>,
pub(crate) last_slot_pos: u64,
pub(crate) has_last_slot: bool,
pub(crate) hash_lo_pages: Vec<Vec<u32>>,
pub(crate) last_key_len: u32,
pub(crate) last_key_b0: u8,
pub(crate) last_key_bm: u8,
pub(crate) last_key_bl: u8,
}

impl AwkArray {
pub fn new() -> AwkArray {
AwkArray { key_chunks: Vec::new(), key_pages: Vec::new(), payload_pages: Vec::new(), tag_pages: Vec::new(), str_id_pages: Vec::new(), slots: Vec::new(), entry_count: 0, live_count: 0, used_slots: 0, active_iters: 0, clear_epoch: 0, split_keys: false, has_last: false, last_hash: 0, last_idx: 0, ctrl: Vec::new(), sip_cache: None, last_slot_pos: 0, has_last_slot: false, hash_lo_pages: Vec::new(), last_key_len: 0, last_key_b0: 0, last_key_bm: 0, last_key_bl: 0 }
}
}

#[inline(always)]
pub(crate) fn hash_key(key: &[u8], sip: SipKey) -> u64 {
awk_hash_key(key, sip)
}

/// Parses a canonical decimal integer in `1..=limit` (no leading zeros, no signs/spaces)
/// and returns its 0-based `split_keys` entry index.
#[inline]
pub(crate) fn parse_canonical_split_idx(key: &[u8], limit: u64) -> Option<u64> {
let n: u64 = key.len() as u64;
if n == 0 || n > 19 {
return None;
}
let b0: u8 = key[0];
if b0 < b'1' || b0 > b'9' {
return None;
}
let mut v: u64 = b0.wrapping_sub(b'0') as u64;
let mut i: u64 = 1;
while i < n {
let c: u8 = key[i as usize];
if c < b'0' || c > b'9' {
return None;
}
v = v.wrapping_mul(10).wrapping_add(c.wrapping_sub(b'0') as u64);
i = i.wrapping_add(1);
}
if v <= limit {
Some(v.wrapping_sub(1))
} else {
None
}
}

#[inline(always)]
pub(crate) fn h2_tag(h: u64) -> u8 {
CTRL_FULL_BIT | (h >> 57) as u8
}

#[inline(always)]
pub(crate) fn key_slice_at(chunks: &Vec<Bytes>, cid: u32, off: u32, len: u32) -> &[u8] {
if len == 0 {
return b"";
}
let lo: u64 = off as u64;
&chunks[cid as u64 as usize][lo as usize..(lo + len as u64) as usize]
}

#[inline(always)]
pub(crate) fn key_bytes_eq(chunks: &Vec<Bytes>, ek: ArrKey, key: &[u8]) -> bool {
let n: u64 = key.len() as u64;
if ek.key_len as u64 != n {
return false;
}
if n == 0 {
return true;
}
let lo: u64 = ek.chunk_off as u64;
let chunk = &chunks[ek.chunk_id as u64 as usize];
if n >= 8 && n <= 16 {
let tail: u64 = n.wrapping_sub(8);
return load_u64_le(chunk, lo) == load_u64_le(key, 0) && load_u64_le(chunk, lo.wrapping_add(tail)) == load_u64_le(key, tail);
}
if n >= 4 && n < 8 {
let tail: u64 = n.wrapping_sub(4);
return load_u32_le(chunk, lo) == load_u32_le(key, 0) && load_u32_le(chunk, lo.wrapping_add(tail)) == load_u32_le(key, tail);
}
if n <= 3 {
return chunk[lo as usize] == key[0] && (n == 1 || (chunk[lo.wrapping_add(n).wrapping_sub(1) as usize] == key[n.wrapping_sub(1) as usize] && (n == 2 || chunk[lo.wrapping_add(1) as usize] == key[1])));
}
rt::bytes::eq(&chunk[lo as usize..lo.wrapping_add(n) as usize], key)
}

#[inline(always)]
pub(crate) fn entry_matches(chunks: &Vec<Bytes>, ek: ArrKey, h_hi: u32, key: &[u8]) -> bool {
ek.hash_hi == h_hi && key_bytes_eq(chunks, ek, key)
}

impl AwkArray {
/// Returns `true` iff live entry `idx` (`< entry_count`) has exact key bytes `key`.
#[inline(always)]
pub fn key_eq_at(&self, idx: u64, key: &[u8]) -> bool {
assert!(idx < self.entry_count);
let p: u64 = idx.wrapping_shr(ARR_PAGE_SHIFT as u32);
let s: u64 = idx & ARR_PAGE_MASK;
self.tag_pages[p as usize][s as usize] != ARR_TAG_DEAD && key_bytes_eq(&self.key_chunks, self.key_pages[p as usize][s as usize], key)
}
}

/// Smallest power-of-two capacity `>= ARR_MIN_SLOTS` keeping `(need + 1) * 4 < cap * 3`.
#[inline]
pub(crate) fn table_cap_for(need: u64) -> u64 {
let mut cap: u64 = ARR_MIN_SLOTS;
let target: u64 = (need + 1) * 4;
while cap * 3 <= target {
cap = cap * 2;
}
cap
}

/// Bump-allocates `key` into the trailing 1 MiB chunk (or a dedicated chunk if oversized).
pub(crate) fn push_key_into_chunks(chunks: &mut Vec<Bytes>, key: &[u8]) -> (u32, u32, u32) {
if key.is_empty() {
return (0, 0, 0);
}
let klen: u32 = key.len() as u64 as u32;
if chunks.is_empty() && (key.len() as u64) <= ARR_KEY_CHUNK_CAP {
let init_cap: u64 = if key.len() < 64 {
64
} else {
key.len() as u64
};
let mut first: Bytes = Bytes::with_capacity(init_cap as usize);
rt::push_bytes(&mut first, key);
chunks.push(first);
return (0, 0, klen);
}
if !chunks.is_empty() {
let last_cid: u64 = chunks.len() as u64 - 1;
let cur_len: u64 = chunks[last_cid as usize].len() as u64;
if cur_len < ARR_KEY_CHUNK_CAP && (key.len() as u64) <= ARR_KEY_CHUNK_CAP - cur_len {
rt::push_bytes(&mut chunks[last_cid as usize], key);
return (last_cid as u32, cur_len as u32, klen);
}
}
let cap: u64 = if key.len() as u64 > ARR_KEY_CHUNK_CAP {
key.len() as u64
} else {
ARR_KEY_CHUNK_CAP
};
let mut next_chunk: Bytes = Bytes::with_capacity(cap as usize);
rt::push_bytes(&mut next_chunk, key);
let new_cid: u32 = chunks.len() as u64 as u32;
chunks.push(next_chunk);
(new_cid, 0, klen)
}

impl AwkArray {
/// Lazily creates `str_id_pages` matching `key_pages`, initialized with `STR_EMPTY`.
pub(crate) fn ensure_str_id_pages(&mut self) {
while self.str_id_pages.len() < self.key_pages.len() {
let pid: u64 = self.str_id_pages.len() as u64;
let plen: u64 = self.key_pages[pid as usize].len() as u64;
let cap: u64 = if pid == 0 && self.key_pages.len() == 1 {
plen
} else {
ARR_PAGE_SIZE
};
let mut pg: Vec<StrId> = Vec::with_capacity(cap as usize);
for _i in 0..plen {
pg.push(STR_EMPTY);
}
self.str_id_pages.push(pg);
}
}
}

impl AwkArray {
/// Appends one entry across the paged SoA columns and returns its global `entry_idx`.
pub(crate) fn push_raw_entry(&mut self, ek: ArrKey, h_lo: u32, payload: u64, tag: u8) -> u64 {
let idx: u64 = self.entry_count;
let p: u64 = idx >> ARR_PAGE_SHIFT;
let has_strs: bool = !self.str_id_pages.is_empty();
if p >= self.key_pages.len() as u64 {
let cap: u64 = if p == 0 {
0
} else {
ARR_PAGE_SIZE
};
self.key_pages.push(Vec::with_capacity(cap as usize));
self.hash_lo_pages.push(Vec::with_capacity(cap as usize));
self.payload_pages.push(Vec::with_capacity(cap as usize));
self.tag_pages.push(Vec::with_capacity(cap as usize));
if has_strs {
self.str_id_pages.push(Vec::with_capacity(cap as usize));
}
}
self.key_pages[p as usize].push(ek);
self.hash_lo_pages[p as usize].push(h_lo);
self.payload_pages[p as usize].push(payload);
self.tag_pages[p as usize].push(tag);
if has_strs {
self.str_id_pages[p as usize].push(STR_EMPTY);
}
self.entry_count = idx + 1;
idx
}
}

impl AwkArray {
#[inline]
pub(crate) fn clear_str_id_at(&mut self, p: u64, s: u64) {
if p < self.str_id_pages.len() as u64 {
self.str_id_pages[p as usize][s as usize] = STR_EMPTY;
}
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn store_num_at(&mut self, p: u64, s: u64, x: f64) -> f64 {
let nv: Val = Val::num(x);
self.tag_pages[p as usize][s as usize] = if nv.is_int() {
ARR_TAG_INT
} else {
ARR_TAG_FLOAT
};
self.payload_pages[p as usize][s as usize] = nv.payload;
x
}
}

impl AwkArray {
/// Reconstructs the `Val` stored at `(p, s)` without retaining its `StrId`.
#[inline(always)]
pub(crate) fn read_entry_val(&self, p: u64, s: u64) -> Val {
let t: u8 = self.tag_pages[p as usize][s as usize];
if t == ARR_TAG_INT {
return Val::int(self.payload_pages[p as usize][s as usize] as i64);
}
if t == ARR_TAG_FLOAT {
return Val::float(f64::from_bits(self.payload_pages[p as usize][s as usize]));
}
if t == ARR_TAG_STR {
let sid: StrId = if p < self.str_id_pages.len() as u64 {
self.str_id_pages[p as usize][s as usize]
} else {
STR_EMPTY
};
return Val::str_val(sid);
}
if t == ARR_TAG_STRNUM {
let sid: StrId = if p < self.str_id_pages.len() as u64 {
self.str_id_pages[p as usize][s as usize]
} else {
STR_EMPTY
};
return Val::strnum(sid, f64::from_bits(self.payload_pages[p as usize][s as usize]));
}
Val::uninit()
}
}

impl AwkArray {
/// Stores an already-owned `new_val` at `(p, s)`, releasing any prior `StrId` via `replace_slot`.
pub(crate) fn write_entry_val(&mut self, pool: &mut StrPool, p: u64, s: u64, new_val: Val) {
let old_t: u8 = self.tag_pages[p as usize][s as usize];
if old_t <= ARR_TAG_FLOAT && (new_val.is_int() || new_val.is_float()) {
self.tag_pages[p as usize][s as usize] = if new_val.is_int() {
ARR_TAG_INT
} else {
ARR_TAG_FLOAT
};
self.payload_pages[p as usize][s as usize] = new_val.payload;
return;
}
let mut slot: Val = self.read_entry_val(p, s);
replace_slot(pool, &mut slot, new_val);
if slot.is_int() {
self.tag_pages[p as usize][s as usize] = ARR_TAG_INT;
self.payload_pages[p as usize][s as usize] = slot.payload;
self.clear_str_id_at(p, s);
return;
}
if slot.is_float() {
self.tag_pages[p as usize][s as usize] = ARR_TAG_FLOAT;
self.payload_pages[p as usize][s as usize] = slot.payload;
self.clear_str_id_at(p, s);
return;
}
if slot.has_str_id() {
let sid: StrId = slot.str_id();
self.tag_pages[p as usize][s as usize] = if slot.is_str() {
ARR_TAG_STR
} else {
ARR_TAG_STRNUM
};
self.payload_pages[p as usize][s as usize] = if slot.is_str() {
0
} else {
slot.payload
};
if sid != STR_EMPTY {
self.ensure_str_id_pages();
self.str_id_pages[p as usize][s as usize] = sid;
} else {
self.clear_str_id_at(p, s);
}
return;
}
// `Uninit` (or unpinned `RecSpan`, which callers must pin before calling `set`).
self.tag_pages[p as usize][s as usize] = ARR_TAG_UNINIT;
self.payload_pages[p as usize][s as usize] = 0;
self.clear_str_id_at(p, s);
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn set_last_meta(&mut self, idx: u64, h: u64, has_slot: bool, spos: u64, key: &[u8]) {
let n: u64 = key.len() as u64;
self.has_last = true;
self.last_idx = idx;
self.last_hash = h;
self.has_last_slot = has_slot;
self.last_slot_pos = spos;
self.last_key_len = n as u32;
if n > 0 {
self.last_key_b0 = key[0];
self.last_key_bm = key[(n >> 1) as usize];
self.last_key_bl = key[(n - 1) as usize];
} else {
self.last_key_b0 = 0;
self.last_key_bm = 0;
self.last_key_bl = 0;
}
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn check_last_bytes_h(&self, key: &[u8], pre_h: u64) -> Option<u64> {
let n: u64 = key.len() as u64;
if !self.has_last || self.last_key_len as u64 != n {
return None;
}
if n > 0 && (self.last_key_bl != key[(n - 1) as usize] || self.last_key_b0 != key[0] || self.last_key_bm != key[(n >> 1) as usize]) {
return None;
}
if pre_h != 0 && self.last_hash != 0 && pre_h != self.last_hash {
return None;
}
let li: u64 = self.last_idx;
if li < self.entry_count {
let lp: u64 = li >> ARR_PAGE_SHIFT;
let ls: u64 = li & ARR_PAGE_MASK;
if self.tag_pages[lp as usize][ls as usize] != ARR_TAG_DEAD {
let ek: ArrKey = self.key_pages[lp as usize][ls as usize];
if ek.key_len as u64 == key.len() as u64 {
if key.is_empty() {
return Some(li);
}
let lo: u64 = ek.chunk_off as u64;
if rt::bytes::eq(&self.key_chunks[ek.chunk_id as u64 as usize][lo as usize..(lo + key.len() as u64) as usize], key) {
return Some(li);
}
}
}
}
None
}
}

impl AwkArray {
#[inline]
pub fn set_last_idx(&mut self, idx: u64) {
self.has_last = true;
self.last_idx = idx;
self.last_hash = 0;
self.has_last_slot = false;
if idx < self.entry_count {
let ek: ArrKey = self.key_pages[(idx >> ARR_PAGE_SHIFT) as usize][(idx & ARR_PAGE_MASK) as usize];
self.last_key_len = ek.key_len;
self.last_key_b0 = if ek.key_len > 0 {
(&self.key_chunks[ek.chunk_id as u64 as usize])[ek.chunk_off as u64 as usize]
} else {
0
};
} else {
self.last_key_len = 0;
self.last_key_b0 = 0;
}
}
}

impl AwkArray {
#[inline]
pub(crate) fn should_compact(&self) -> bool {
self.entry_count > self.live_count * 2 + ARR_COMPACT_SLACK
}
}

impl AwkArray {
/// Compacts live entries into dense pages and repacked 1 MiB key chunks.
/// Caller MUST guarantee `active_iters == 0` and call `rebuild_table` immediately after.
/// Live `StrId` ownership transfers directly with zero retain/release traffic.
pub(crate) fn compact_entries(&mut self) {
let old_total: u64 = self.entry_count;
let has_strs: bool = !self.str_id_pages.is_empty();
let mut fresh: AwkArray = AwkArray::new();
for i in 0..old_total {
let p: u64 = i >> ARR_PAGE_SHIFT;
let s: u64 = i & ARR_PAGE_MASK;
let t: u8 = self.tag_pages[p as usize][s as usize];
if t != ARR_TAG_DEAD {
let old_ek: ArrKey = self.key_pages[p as usize][s as usize];
let (ncid, noff, nklen) = if old_ek.key_len == 0 {
(0u32, 0u32, 0u32)
} else {
let ks = key_slice_at(&self.key_chunks, old_ek.chunk_id, old_ek.chunk_off, old_ek.key_len);
push_key_into_chunks(&mut fresh.key_chunks, ks)
};
let new_ek: ArrKey = ArrKey { hash_hi: old_ek.hash_hi, chunk_id: ncid, chunk_off: noff, key_len: nklen };
let new_idx: u64 = fresh.push_raw_entry(new_ek, self.hash_lo_pages[p as usize][s as usize], self.payload_pages[p as usize][s as usize], t);
if has_strs && (t == ARR_TAG_STR || t == ARR_TAG_STRNUM) && p < self.str_id_pages.len() as u64 {
let sid: StrId = self.str_id_pages[p as usize][s as usize];
if sid != STR_EMPTY {
fresh.ensure_str_id_pages();
fresh.str_id_pages[(new_idx >> ARR_PAGE_SHIFT) as usize][(new_idx & ARR_PAGE_MASK) as usize] = sid;
}
}
}
}
self.key_chunks = fresh.key_chunks;
self.key_pages = fresh.key_pages;
self.hash_lo_pages = fresh.hash_lo_pages;
self.payload_pages = fresh.payload_pages;
self.tag_pages = fresh.tag_pages;
self.str_id_pages = fresh.str_id_pages;
self.entry_count = fresh.entry_count;
self.has_last = false;
self.has_last_slot = false;
self.split_keys = false;
}
}

impl AwkArray {
/// Rebuilds `slots` and `ctrl` to power-of-two `new_cap`, preserving every live `entry_idx`.
pub(crate) fn rebuild_table(&mut self, new_cap: u64, _sip: SipKey, compacted: bool) {
let mut new_slots: Vec<u32> = vec![ARR_SLOT_EMPTY; new_cap as usize];
let mut new_ctrl: Vec<u8> = vec![CTRL_EMPTY; new_cap as usize];
let mask: u64 = new_cap.wrapping_sub(1);
let mut used: u64 = 0;
if !compacted && !self.slots.is_empty() {
for old_pos in 0..self.slots.len() as u64 {
let c: u8 = self.ctrl[old_pos as usize];
if c != CTRL_EMPTY && c != CTRL_TOMB {
let raw: u32 = self.slots[old_pos as usize];
let idx: u64 = raw.wrapping_sub(1) as u64;
let p: u64 = idx.wrapping_shr(ARR_PAGE_SHIFT as u32);
let s: u64 = idx & ARR_PAGE_MASK;
let h: u64 = ((self.key_pages[p as usize][s as usize].hash_hi as u64) << 32) | self.hash_lo_pages[p as usize][s as usize] as u64;
let mut pos: u64 = h & mask;
while new_ctrl[pos as usize] != CTRL_EMPTY {
pos = pos.wrapping_add(1) & mask;
}
new_ctrl[pos as usize] = c;
new_slots[pos as usize] = raw;
used = used.wrapping_add(1);
}
}
} else {
for idx in 0..self.entry_count {
let p: u64 = idx.wrapping_shr(ARR_PAGE_SHIFT as u32);
let s: u64 = idx & ARR_PAGE_MASK;
if self.tag_pages[p as usize][s as usize] != ARR_TAG_DEAD {
let ek: ArrKey = self.key_pages[p as usize][s as usize];
let h: u64 = ((ek.hash_hi as u64) << 32) | self.hash_lo_pages[p as usize][s as usize] as u64;
let mut pos: u64 = h & mask;
while new_ctrl[pos as usize] != CTRL_EMPTY {
pos = pos.wrapping_add(1) & mask;
}
new_ctrl[pos as usize] = h2_tag(h);
new_slots[pos as usize] = idx.wrapping_add(1) as u32;
used = used.wrapping_add(1);
}
}
}
self.slots = new_slots;
self.ctrl = new_ctrl;
self.used_slots = used;
self.has_last = false;
self.has_last_slot = false;
}
}

impl AwkArray {
pub(crate) fn ensure_capacity(&mut self, sip: SipKey) {
let cap: u64 = self.slots.len() as u64;
if cap == 0 {
self.rebuild_table(ARR_MIN_SLOTS, sip, false);
return;
}
if (self.used_slots + 1) * 4 >= cap * 3 {
let compacted: bool = self.active_iters == 0 && self.should_compact();
if compacted {
self.compact_entries();
}
let next_cap: u64 = if self.live_count * 4 <= cap {
cap
} else {
cap * 2
};
self.rebuild_table(next_cap, sip, compacted);
}
}
}

impl AwkArray {
pub(crate) fn compact_deferred(&mut self) {
if let Some(sip) = self.sip_cache {
self.compact_entries();
{ let new_cap = table_cap_for(self.live_count); self.rebuild_table(new_cap, sip, true) };
}
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn find_entry_with_hash_pos(&self, key: &[u8], h: u64) -> Option<(u64, u64)> {
let tag: u8 = h2_tag(h);
let h_hi: u32 = (h >> 32) as u32;
let mask: u64 = (self.ctrl.len() as u64).wrapping_sub(1);
let mut pos: u64 = h & mask;
loop {
let c: u8 = self.ctrl[pos as usize];
if c == CTRL_EMPTY {
return None;
}
if c == tag {
let idx: u64 = self.slots[pos as usize].wrapping_sub(1) as u64;
let ek: ArrKey = self.key_pages[idx.wrapping_shr(ARR_PAGE_SHIFT as u32) as usize][(idx & ARR_PAGE_MASK) as usize];
if entry_matches(&self.key_chunks, ek, h_hi, key) {
return Some((idx, pos));
}
}
pos = pos.wrapping_add(1) & mask;
}
}
}

impl AwkArray {
#[cold]
pub(crate) fn ensure_entry_slow(&mut self, key: &[u8], h: u64, sip: SipKey) -> (u64, u64) {
self.sip_cache = Some(sip);
self.ensure_capacity(sip);
let tag: u8 = h2_tag(h);
let h_hi: u32 = (h >> 32) as u32;
let mask: u64 = (self.ctrl.len() as u64).wrapping_sub(1);
let mut pos: u64 = h & mask;
let mut first_tomb: Option<u64> = None;
loop {
let c: u8 = self.ctrl[pos as usize];
if c == CTRL_EMPTY {
let insert_pos: u64 = match first_tomb {
Some(tp) => tp,
None => {
self.used_slots = self.used_slots.wrapping_add(1);
pos
},
};
let (cid, coff, klen) = push_key_into_chunks(&mut self.key_chunks, key);
let ek: ArrKey = ArrKey { hash_hi: h_hi, chunk_id: cid, chunk_off: coff, key_len: klen };
let idx: u64 = self.push_raw_entry(ek, (h & 0xffff_ffff) as u32, 0, ARR_TAG_UNINIT);
self.ctrl[insert_pos as usize] = tag;
self.slots[insert_pos as usize] = idx.wrapping_add(1) as u32;
self.live_count = self.live_count.wrapping_add(1);
self.split_keys = (idx == 0 || self.split_keys) && self.active_iters == 0 && self.live_count == self.entry_count && matches!(parse_canonical_split_idx(key, idx.wrapping_add(1)), Some(si) if si == idx);
return (idx, insert_pos);
}
if c == CTRL_TOMB {
if matches!(first_tomb, None) {
first_tomb = Some(pos);
}
} else if c == tag {
let idx: u64 = self.slots[pos as usize].wrapping_sub(1) as u64;
let ek: ArrKey = self.key_pages[idx.wrapping_shr(ARR_PAGE_SHIFT as u32) as usize][(idx & ARR_PAGE_MASK) as usize];
if entry_matches(&self.key_chunks, ek, h_hi, key) {
return (idx, pos);
}
}
pos = pos.wrapping_add(1) & mask;
}
}
}

impl AwkArray {
/// Ensures `key` exists (inserting `Uninit` if absent) using optional precomputed `pre_h` (`0` = compute).
/// Does not take `StrPool`, so callers may borrow `key` directly from `StrPool` before mutating it.
pub fn ensure_entry_h(&mut self, key: &[u8], pre_h: u64, sip: SipKey) -> u64 {
if self.split_keys {
if let Some(idx) = parse_canonical_split_idx(key, self.entry_count) {
return idx;
}
}
if let Some(li) = self.check_last_bytes_h(key, pre_h) {
return li;
}
let h: u64 = if pre_h != 0 {
pre_h
} else {
hash_key(key, sip)
};
if !self.ctrl.is_empty() {
if let Some((idx0, pos)) = self.find_entry_with_hash_pos(key, h) {
self.set_last_meta(idx0, h, true, pos, key);
return idx0;
}
}
let (idx, spos) = self.ensure_entry_slow(key, h, sip);
self.set_last_meta(idx, h, true, spos, key);
idx
}
}

impl AwkArray {
#[inline(always)]
pub fn read_entry_at(&self, idx: u64) -> Val {
self.read_entry_val(idx >> ARR_PAGE_SHIFT, idx & ARR_PAGE_MASK)
}
}

impl AwkArray {
#[inline]
pub fn write_entry_at(&mut self, pool: &mut StrPool, idx: u64, new_val: Val) {
self.write_entry_val(pool, idx >> ARR_PAGE_SHIFT, idx & ARR_PAGE_MASK, new_val);
}
}

impl AwkArray {
/// Combined `ensure_entry_h` + `add_num_at` on one `mut arr` borrow (returns resolved `last_hash`
/// when available so callers can cache per-record field hashes without re-indexing `globals_arr`).
#[inline(always)]
pub fn ensure_add_num_h(&mut self, pool: &mut StrPool, key: &[u8], pre_h: u64, sip: SipKey, delta: f64, consts: &[u8], spans: &[ByteSpan]) -> u64 {
let eidx: u64 = self.ensure_entry_h(key, pre_h, sip);
let _ = self.add_num_at(pool, eidx, delta, consts, spans);
if pre_h == 0 && !self.split_keys && self.has_last {
self.last_hash
} else {
0
}
}
}

impl AwkArray {
#[inline(always)]
pub fn add_int_at(&mut self, idx: u64, delta_i: i64) -> bool {
let p: u64 = idx.wrapping_shr(ARR_PAGE_SHIFT as u32);
let s: u64 = idx & ARR_PAGE_MASK;
let t: u8 = self.tag_pages[p as usize][s as usize];
if t == ARR_TAG_INT {
let cur: i64 = self.payload_pages[p as usize][s as usize] as i64;
if delta_i >= 0 && cur <= I53_MAX.wrapping_sub(delta_i) {
self.payload_pages[p as usize][s as usize] = cur.wrapping_add(delta_i) as u64;
return true;
}
} else if t == ARR_TAG_UNINIT && delta_i >= 0 && delta_i <= I53_MAX {
self.tag_pages[p as usize][s as usize] = ARR_TAG_INT;
self.payload_pages[p as usize][s as usize] = delta_i as u64;
return true;
}
false
}
}

impl AwkArray {
#[inline(always)]
pub fn add_num_at(&mut self, pool: &mut StrPool, idx: u64, delta: f64, consts: &[u8], spans: &[ByteSpan]) -> f64 {
let p: u64 = idx >> ARR_PAGE_SHIFT;
let s: u64 = idx & ARR_PAGE_MASK;
let t: u8 = self.tag_pages[p as usize][s as usize];
if t == ARR_TAG_INT {
let cur: i64 = self.payload_pages[p as usize][s as usize] as i64;
if delta == 1.0 && cur < I53_MAX {
let nxt: i64 = cur + 1;
self.payload_pages[p as usize][s as usize] = nxt as u64;
return nxt as f64;
}
if delta == -1.0 && cur > I53_MIN {
let nxt: i64 = cur - 1;
self.payload_pages[p as usize][s as usize] = nxt as u64;
return nxt as f64;
}
return self.store_num_at(p, s, cur as f64 + delta);
}
if t == ARR_TAG_UNINIT {
if delta == 1.0 {
self.tag_pages[p as usize][s as usize] = ARR_TAG_INT;
self.payload_pages[p as usize][s as usize] = 1;
return 1.0;
}
if delta == -1.0 {
self.tag_pages[p as usize][s as usize] = ARR_TAG_INT;
self.payload_pages[p as usize][s as usize] = (-1i64) as u64;
return -1.0;
}
return self.store_num_at(p, s, 0.0 + delta);
}
if t == ARR_TAG_FLOAT {
return { let x = f64::from_bits(self.payload_pages[p as usize][s as usize]) + delta; self.store_num_at(p, s, x) };
}
let old_n: f64 = val_to_num(self.read_entry_val(p, s), pool, consts, spans);
let new_n: f64 = old_n + delta;
self.write_entry_val(pool, p, s, Val::num(new_n));
new_n
}
}

impl AwkArray {
#[inline]
pub fn len(&self) -> u64 {
self.live_count
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn lookup_idx_h(&mut self, key: &[u8], pre_h: u64, sip: SipKey) -> Option<u64> {
if self.live_count == 0 {
return None;
}
if self.split_keys {
return match parse_canonical_split_idx(key, self.entry_count) {
Some(idx) => {
self.set_last_meta(idx, 0, false, 0, key);
Some(idx)
},
None => None,
};
}
if self.ctrl.is_empty() {
return None;
}
if let Some(li) = self.check_last_bytes_h(key, pre_h) {
return Some(li);
}
let h: u64 = if pre_h != 0 {
pre_h
} else {
hash_key(key, sip)
};
match self.find_entry_with_hash_pos(key, h) {
Some((idx, pos)) => {
self.set_last_meta(idx, h, true, pos, key);
Some(idx)
},
None => None,
}
}
}

impl AwkArray {
pub fn contains_h(&mut self, key: &[u8], pre_h: u64, sip: SipKey) -> bool {
matches!(self.lookup_idx_h(key, pre_h, sip), Some(_))
}
}

impl AwkArray {
#[inline]
pub fn contains(&mut self, key: &[u8], sip: SipKey) -> bool {
self.contains_h(key, 0, sip)
}
}

impl AwkArray {
/// Looks up `key` without vivifying; returns `None` when absent.
/// Returned `Val` is NOT retained; caller uses `copy_slot` when storing into a slot.
pub fn get(&mut self, key: &[u8], sip: SipKey) -> Option<Val> {
match self.lookup_idx_h(key, 0, sip) {
Some(idx) => Some(self.read_entry_val(idx >> ARR_PAGE_SHIFT, idx & ARR_PAGE_MASK)),
None => None,
}
}
}

impl AwkArray {
/// Looks up `key`, inserting `Val.uninit()` if absent (AWK read vivification).
/// Returned `Val` is NOT retained; caller uses `copy_slot` when storing into a slot.
pub fn get_or_vivify(&mut self, key: &[u8], sip: SipKey) -> Val {
let idx: u64 = self.ensure_entry_h(key, 0, sip);
self.read_entry_val(idx >> ARR_PAGE_SHIFT, idx & ARR_PAGE_MASK)
}
}

impl AwkArray {
/// Stores an already-owned `new_val` at `key`, releasing any prior `StrId` into `pool`.
pub fn set(&mut self, pool: &mut StrPool, key: &[u8], new_val: Val, sip: SipKey) {
let idx: u64 = self.ensure_entry_h(key, 0, sip);
self.write_entry_val(pool, idx >> ARR_PAGE_SHIFT, idx & ARR_PAGE_MASK, new_val);
}
}

impl AwkArray {
/// Adds `delta` numerically to `arr[key]` (vivifying if absent) and returns the new value.
pub fn add_num(&mut self, pool: &mut StrPool, key: &[u8], delta: f64, consts: &[u8], spans: &[ByteSpan], sip: SipKey) -> f64 {
let idx: u64 = self.ensure_entry_h(key, 0, sip);
self.add_num_at(pool, idx, delta, consts, spans)
}
}

impl AwkArray {
#[inline]
pub(crate) fn tombstone_at(&mut self, idx: u64, pos: u64) -> Val {
let p: u64 = idx >> ARR_PAGE_SHIFT;
let s: u64 = idx & ARR_PAGE_MASK;
let slot: Val = self.read_entry_val(p, s);
self.tag_pages[p as usize][s as usize] = ARR_TAG_DEAD;
self.payload_pages[p as usize][s as usize] = 0;
self.clear_str_id_at(p, s);
self.ctrl[pos as usize] = CTRL_TOMB;
self.slots[pos as usize] = ARR_SLOT_TOMB;
self.live_count -= 1;
self.split_keys = false;
self.has_last = false;
self.has_last_slot = false;
slot
}
}

impl AwkArray {
/// Removes `key` from the table without touching `StrPool`, returning the displaced `Val` (if any).
/// Caller MUST drop the returned `Val` and call `arr.clear(mut pool)` if `live_count == 0 && active_iters == 0`.
pub fn unlink_key_h(&mut self, key: &[u8], pre_h: u64, sip: SipKey) -> Option<Val> {
let cap: u64 = self.ctrl.len() as u64;
if cap == 0 || self.live_count == 0 {
return None;
}
if self.split_keys && matches!(parse_canonical_split_idx(key, self.entry_count), None) {
return None;
}
if let Some(li) = self.check_last_bytes_h(key, pre_h) {
let want: u32 = li.wrapping_add(1) as u32;
if self.has_last_slot && self.last_slot_pos < cap && self.slots[self.last_slot_pos as usize] == want {
return Some({ let pos = self.last_slot_pos; self.tombstone_at(li, pos) });
}
let lp: u64 = li.wrapping_shr(ARR_PAGE_SHIFT as u32);
let ls: u64 = li & ARR_PAGE_MASK;
let h: u64 = ((self.key_pages[lp as usize][ls as usize].hash_hi as u64) << 32) | self.hash_lo_pages[lp as usize][ls as usize] as u64;
let mask: u64 = cap.wrapping_sub(1);
let mut pos: u64 = h & mask;
loop {
let c: u8 = self.ctrl[pos as usize];
if c == CTRL_EMPTY {
return None;
}
if c != CTRL_TOMB && self.slots[pos as usize] == want {
return Some(self.tombstone_at(li, pos));
}
pos = pos.wrapping_add(1) & mask;
}
}
let h: u64 = if pre_h != 0 {
pre_h
} else {
hash_key(key, sip)
};
match self.find_entry_with_hash_pos(key, h) {
Some((idx, pos)) => Some(self.tombstone_at(idx, pos)),
None => None,
}
}
}

impl AwkArray {
/// Deletes `key`, releasing its `StrId` into `pool`. While `active_iters > 0`, marks
/// `ARR_TAG_DEAD` without compacting or calling `clear()`.
pub fn delete_key(&mut self, pool: &mut StrPool, key: &[u8], sip: SipKey) {
if let Some(v) = self.unlink_key_h(key, 0, sip) {
let mut slot: Val = v;
drop_slot(pool, &mut slot);
if self.live_count == 0 && self.active_iters == 0 {
self.clear(pool);
}
}
}
}

impl AwkArray {
#[inline(always)]
pub(crate) fn write_strnum_tag(&mut self, p: u64, s: u64, is_sn: bool, sn_bits: u64) {
self.tag_pages[p as usize][s as usize] = if is_sn {
ARR_TAG_STRNUM
} else {
ARR_TAG_STR
};
self.payload_pages[p as usize][s as usize] = if is_sn {
sn_bits
} else {
0
};
}
}

impl AwkArray {
/// Zero-`Result` single-page in-place overwrite for an existing `split_keys` entry when
/// `slice` is empty or fits inside the entry's uniquely owned `StrPool` buffer (`refs == 1`).
/// Returns `false` when the caller must fall back to `reuse_split_entry`.
#[inline]
pub fn reuse_split_entry_inplace(&mut self, pool: &mut StrPool, s: u64, slice: &[u8]) -> bool {
let old_tag: u8 = self.tag_pages[0][s as usize];
let old_sid: StrId = if old_tag == ARR_TAG_STR || old_tag == ARR_TAG_STRNUM {
self.str_id_pages[0][s as usize]
} else {
STR_EMPTY
};
if slice.is_empty() {
if old_sid.is_dyn() {
pool.release(old_sid);
}
self.tag_pages[0][s as usize] = ARR_TAG_STR;
self.payload_pages[0][s as usize] = 0;
self.str_id_pages[0][s as usize] = STR_EMPTY;
return true;
}
if !old_sid.is_dyn() {
return false;
}
let idx: u64 = old_sid.index();
if pool.refs[idx as usize] != 1 {
return false;
}
let cap: u64 = pool.bufs[idx as usize].bytes.capacity() as u64;
if cap < slice.len() as u64 || cap > STR_POOL_MAX_REUSE_CAP {
return false;
}
pool.bufs[idx as usize].bytes.clear();
rt::push_bytes(&mut pool.bufs[idx as usize].bytes, slice);
pool.hashes[idx as usize] = 0;
let b0: u8 = slice[0];
let maybe_num: bool = (b0 >= b'0' && b0 <= b'9') || b0 == b'-' || b0 == b'+' || b0 == b'.' || b0 <= b' ' || (b0 | 32) == b'i' || (b0 | 32) == b'n';
let (is_sn, sn_bits) = if maybe_num {
parse_strnum_bits(slice)
} else {
(false, 0)
};
self.write_strnum_tag(0, s, is_sn, sn_bits);
true
}
}

impl AwkArray {
/// Overwrites existing `split_keys` entry `idx` in place, reusing its `StrPool` slot when `refs == 1`.
pub fn reuse_split_entry(&mut self, pool: &mut StrPool, idx: u64, slice: &[u8]) -> Result<(), RuntimeError> {
let p: u64 = idx >> ARR_PAGE_SHIFT;
let s: u64 = idx & ARR_PAGE_MASK;
if p == 0 && !self.str_id_pages.is_empty() && self.reuse_split_entry_inplace(pool, s, slice) {
return Ok(());
}
let old_tag: u8 = self.tag_pages[p as usize][s as usize];
let old_sid: StrId = if (old_tag == ARR_TAG_STR || old_tag == ARR_TAG_STRNUM) && p < self.str_id_pages.len() as u64 {
self.str_id_pages[p as usize][s as usize]
} else {
STR_EMPTY
};
let nid: StrId = pool.replace_bytes(old_sid, slice)?;
if slice.is_empty() {
self.tag_pages[p as usize][s as usize] = ARR_TAG_STR;
self.payload_pages[p as usize][s as usize] = 0;
self.clear_str_id_at(p, s);
return Ok(());
}
let (is_sn, sn_bits) = parse_strnum_bits(slice);
self.write_strnum_tag(p, s, is_sn, sn_bits);
if p >= self.str_id_pages.len() as u64 {
self.ensure_str_id_pages();
}
self.str_id_pages[p as usize][s as usize] = nid;
Ok(())
}
}

impl AwkArray {
/// Shrinks a single-page `split_keys` array from `entry_count` down to `new_count` (`0 < new_count < entry_count`),
/// releasing trailing `StrId`s and keeping `split_keys == true`. Returns `false` if multi-page.
pub fn shrink_split_tail(&mut self, pool: &mut StrPool, new_count: u64, sip: SipKey) -> bool {
if self.key_pages.len() != 1 || self.key_chunks.len() > 1 || self.ctrl.is_empty() {
return false;
}
let old_count: u64 = self.entry_count;
let first_ek: ArrKey = self.key_pages[0][new_count as usize];
if first_ek.chunk_id != 0 {
return false;
}
let has_strs: bool = self.str_id_pages.len() == 1;
let mask: u64 = (self.ctrl.len() as u64).wrapping_sub(1);
for idx in new_count..old_count {
let ek: ArrKey = self.key_pages[0][idx as usize];
let h: u64 = ((ek.hash_hi as u64) << 32) | self.hash_lo_pages[0][idx as usize] as u64;
let want: u32 = idx.wrapping_add(1) as u32;
let mut pos: u64 = h & mask;
loop {
let c: u8 = self.ctrl[pos as usize];
if c == CTRL_EMPTY {
break;
}
if c != CTRL_TOMB && self.slots[pos as usize] == want {
self.ctrl[pos as usize] = CTRL_TOMB;
self.slots[pos as usize] = ARR_SLOT_TOMB;
break;
}
pos = pos.wrapping_add(1) & mask;
}
if has_strs {
let t: u8 = self.tag_pages[0][idx as usize];
if t == ARR_TAG_STR || t == ARR_TAG_STRNUM {
let sid: StrId = self.str_id_pages[0][idx as usize];
if sid.is_dyn() {
pool.release(sid);
}
}
}
}
self.key_pages[0].truncate(new_count as usize);
self.hash_lo_pages[0].truncate(new_count as usize);
self.payload_pages[0].truncate(new_count as usize);
self.tag_pages[0].truncate(new_count as usize);
if has_strs {
self.str_id_pages[0].truncate(new_count as usize);
}
if self.key_chunks.len() == 1 && (first_ek.chunk_off as u64) <= self.key_chunks[0].len() as u64 {
self.key_chunks[0].truncate(first_ek.chunk_off as u64 as usize);
}
self.entry_count = new_count;
self.live_count = new_count;
self.has_last = false;
self.has_last_slot = false;
self.split_keys = true;
true
}
}

impl AwkArray {
/// Clears all entries, releasing every live `StrId` into `pool`, and increments `clear_epoch`.
/// Retains the first key chunk (up to 1 MiB), first entry page, and small slot table
/// (up to 65,536 slots) so repeated `split`/`delete` loops avoid allocation churn.
pub fn clear(&mut self, pool: &mut StrPool) {
self.has_last = false;
self.has_last_slot = false;
self.clear_epoch = self.clear_epoch.wrapping_add(1);
self.split_keys = false;
self.sip_cache = None;
if self.entry_count == 0 && self.used_slots == 0 && self.key_chunks.is_empty() && self.slots.is_empty() {
return;
}
if !self.str_id_pages.is_empty() {
for p in 0..self.str_id_pages.len() as u64 {
let plen: u64 = self.tag_pages[p as usize].len() as u64;
for s in 0..plen {
let t: u8 = self.tag_pages[p as usize][s as usize];
if t == ARR_TAG_STR || t == ARR_TAG_STRNUM {
let mut slot: Val = self.read_entry_val(p, s);
drop_slot(pool, &mut slot);
}
}
}
if self.str_id_pages.len() > 1 {
self.str_id_pages.truncate(1);
}
if self.str_id_pages.len() == 1 {
self.str_id_pages[0].clear();
}
}
if self.key_chunks.len() > 1 {
self.key_chunks.truncate(1);
}
if self.key_chunks.len() == 1 {
if (self.key_chunks[0].capacity() as u64) <= ARR_KEY_CHUNK_CAP {
self.key_chunks[0].clear();
} else {
self.key_chunks.clear();
}
}
if self.key_pages.len() > 1 {
self.key_pages.truncate(1);
self.hash_lo_pages.truncate(1);
self.payload_pages.truncate(1);
self.tag_pages.truncate(1);
}
if self.key_pages.len() == 1 {
self.key_pages[0].clear();
self.hash_lo_pages[0].clear();
self.payload_pages[0].clear();
self.tag_pages[0].clear();
}
if (self.slots.len() as u64) <= ARR_RETAIN_MAX_SLOTS {
for i in 0..self.slots.len() as u64 {
self.slots[i as usize] = ARR_SLOT_EMPTY;
self.ctrl[i as usize] = CTRL_EMPTY;
}
} else {
self.slots = Vec::new();
self.ctrl = Vec::new();
}
self.entry_count = 0;
self.live_count = 0;
self.used_slots = 0;
}
}

impl AwkArray {
/// Begins a lazy iteration, incrementing `active_iters` and capturing `(entry_count, clear_epoch)`.
/// The caller initializes `cursor: u64 = 0` and passes it to `iter_next_idx`.
#[inline]
pub fn iter_begin(&mut self) -> (u64, u64) {
self.active_iters += 1;
(self.entry_count, self.clear_epoch)
}
}

impl AwkArray {
/// Advances `cursor` to the next live entry index `< limit` when `clear_epoch` matches.
/// Returns `.Some(idx)` with `cursor` set to `idx + 1`, or `.None` when exhausted or invalidated.
pub fn iter_next_idx(&self, cursor: &mut u64, limit: u64, clear_epoch: u64) -> Option<u64> {
if self.clear_epoch != clear_epoch {
return None;
}
let bound: u64 = if limit < self.entry_count {
limit
} else {
self.entry_count
};
let mut cur: u64 = *cursor;
while cur < bound {
let p: u64 = cur >> ARR_PAGE_SHIFT;
let base: u64 = p << ARR_PAGE_SHIFT;
let page_end: u64 = base + ARR_PAGE_SIZE;
let stop: u64 = if page_end < bound {
page_end
} else {
bound
};
let mut j: u64 = cur - base;
let end_s: u64 = stop - base;
while j < end_s {
if self.tag_pages[p as usize][j as usize] != ARR_TAG_DEAD {
let idx: u64 = base + j;
*cursor = idx + 1;
return Some(idx);
}
j += 1;
}
cur = stop;
}
*cursor = bound;
None
}
}

impl AwkArray {
/// Clears `out` and copies the key bytes of live entry `entry_idx` into `out`.
/// Leaves `out` empty if `entry_idx` is out of range, dead, or the empty key.
pub fn copy_key_into(&self, entry_idx: u64, out: &mut Bytes) {
out.clear();
if entry_idx >= self.entry_count {
return;
}
let p: u64 = entry_idx >> ARR_PAGE_SHIFT;
let s: u64 = entry_idx & ARR_PAGE_MASK;
if self.tag_pages[p as usize][s as usize] == ARR_TAG_DEAD {
return;
}
let ek: ArrKey = self.key_pages[p as usize][s as usize];
if ek.key_len > 0 {
rt::push_bytes(out, key_slice_at(&self.key_chunks, ek.chunk_id, ek.chunk_off, ek.key_len));
}
}
}

impl AwkArray {
/// Copies the key bytes of live entry `entry_idx` directly into `pool` without an intermediate buffer.
pub fn alloc_key_str(&self, entry_idx: u64, pool: &mut StrPool) -> Result<StrId, RuntimeError> {
if entry_idx >= self.entry_count {
return Ok(STR_EMPTY);
}
let p: u64 = entry_idx >> ARR_PAGE_SHIFT;
let s: u64 = entry_idx & ARR_PAGE_MASK;
if self.tag_pages[p as usize][s as usize] == ARR_TAG_DEAD {
return Ok(STR_EMPTY);
}
let ek: ArrKey = self.key_pages[p as usize][s as usize];
if ek.key_len == 0 {
return Ok(STR_EMPTY);
}
pool.alloc_bytes(key_slice_at(&self.key_chunks, ek.chunk_id, ek.chunk_off, ek.key_len))
}
}

impl AwkArray {
/// Ends an iterator, decrementing `active_iters` and running deferred `clear()` or
/// compaction once `active_iters` drops to `0`.
pub fn iter_end(&mut self, pool: &mut StrPool) {
if self.active_iters == 0 {
return;
}
self.active_iters -= 1;
if self.active_iters == 0 {
if self.live_count == 0 {
if self.entry_count > 0 || self.used_slots > 0 {
self.clear(pool);
}
} else if self.should_compact() {
self.compact_deferred();
}
}
}
}

/// Reusable pool of `AwkArray` allocations for function-local arrays (`LocalSlot.OwnedArr`).
#[derive(Debug)]
pub struct ArrayPool {
pub arrays: Vec<AwkArray>,
pub free_ids: Vec<u32>,
}

impl ArrayPool {
pub fn new() -> ArrayPool {
ArrayPool { arrays: Vec::new(), free_ids: Vec::new() }
}
}

impl ArrayPool {
pub fn alloc(&mut self) -> u32 {
let reused: Option<u32> = self.free_ids.pop().ok_or(NotFound {}).ok();
match reused {
Some(id) => id,
None => {
let id: u32 = self.arrays.len() as u64 as u32;
self.arrays.push(AwkArray::new());
id
},
}
}
}

impl ArrayPool {
pub fn release(&mut self, id: u32, pool: &mut StrPool) {
let idx: u64 = id as u64;
if idx < self.arrays.len() as u64 {
self.arrays[idx as usize].clear(pool);
self.arrays[idx as usize].active_iters = 0;
self.free_ids.push(id);
}
}
}
