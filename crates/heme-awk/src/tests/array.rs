//! `apps/bawk2/array_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_record::*;
#[allow(unused_imports)]
use crate::tests_regex_ere::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn test_sip_a() -> SipKey {
rt::SipKey::from_bytes([0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00, 0x0f, 0x0e, 0x0d, 0x0c, 0x0b, 0x0a, 0x09, 0x08])
}

pub(crate) fn test_sip_b() -> SipKey {
rt::SipKey::from_bytes([0xa1, 0xb2, 0xc3, 0xd4, 0xe5, 0xf6, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0x00])
}

pub(crate) fn make_key_bytes(prefix: &str, n: u64) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(prefix.len() + 20);
rt::push_bytes(&mut b, prefix.as_bytes());
if n == 0 {
rt::push_byte(&mut b, 48);
return b;
}
let mut rev: [u8; 20] = [0u8; 20];
let mut len: u64 = 0;
let mut v: u64 = n;
while v > 0 {
rev[len as usize] = 48 + (v % 10) as u8;
v = v / 10;
len += 1;
}
while len > 0 {
len -= 1;
rt::push_byte(&mut b, rev[len as usize]);
}
b
}

pub(crate) fn alloc_str_val(pool: &mut StrPool, s: &[u8]) -> Result<Val, RuntimeError> {
let id: StrId = pool.alloc_bytes(s)?;
Ok(Val::str_val(id))
}

pub(crate) fn alloc_strnum_val(pool: &mut StrPool, s: &[u8], x: f64) -> Result<Val, RuntimeError> {
let id: StrId = pool.alloc_bytes(s)?;
Ok(Val::strnum(id, x))
}

pub(crate) fn set_str(arr: &mut AwkArray, pool: &mut StrPool, key: &[u8], val: &[u8], sip: SipKey) -> Result<(), RuntimeError> {
let v: Val = alloc_str_val(pool, val)?;
arr.set(pool, key, v, sip);
Ok(())
}

/// Counts reachable dynamic `StrId`s across `arr` into `counts` and asserts structural
/// invariants on all public `AwkArray` fields.
pub(crate) fn check_arr_invariants(arr: &AwkArray, counts: &mut Vec<u32>, check_slots: bool) {
assert_eq!(arr.key_pages.len() as u64, arr.payload_pages.len() as u64);
assert_eq!(arr.key_pages.len() as u64, arr.tag_pages.len() as u64);
assert!((arr.str_id_pages.is_empty() || arr.str_id_pages.len() == arr.key_pages.len()));
let mut total: u64 = 0;
let mut live: u64 = 0;
let has_strs: bool = !arr.str_id_pages.is_empty();
for p in 0..arr.key_pages.len() as u64 {
let plen: u64 = arr.key_pages[p as usize].len() as u64;
assert_eq!(arr.payload_pages[p as usize].len() as u64, plen);
assert_eq!(arr.tag_pages[p as usize].len() as u64, plen);
if p + 1 < arr.key_pages.len() as u64 {
assert_eq!(plen, ARR_PAGE_SIZE);
} else {
assert!(plen <= ARR_PAGE_SIZE);
}
if has_strs {
assert_eq!(arr.str_id_pages[p as usize].len() as u64, plen);
}
for s in 0..plen {
let t: u8 = arr.tag_pages[p as usize][s as usize];
assert!(t <= ARR_TAG_STRNUM);
if t != ARR_TAG_DEAD {
live += 1;
if has_strs && (t == ARR_TAG_STR || t == ARR_TAG_STRNUM) {
let sid: StrId = arr.str_id_pages[p as usize][s as usize];
if sid.is_dyn() {
let si: u64 = sid.index();
counts[si as usize] = counts[si as usize] + 1;
}
}
} else if has_strs {
assert!(arr.str_id_pages[p as usize][s as usize] == STR_EMPTY);
}
if has_strs && (t == ARR_TAG_UNINIT || t == ARR_TAG_INT || t == ARR_TAG_FLOAT) {
assert!(arr.str_id_pages[p as usize][s as usize] == STR_EMPTY);
}
}
total += plen;
}
assert_eq!(total, arr.entry_count);
assert_eq!(live, arr.live_count);
let cap: u64 = arr.slots.len() as u64;
if cap == 0 {
assert_eq!(arr.used_slots, 0);
assert_eq!(arr.live_count, 0);
} else {
assert_eq!((cap & (cap - 1)), 0);
if check_slots {
let mut seen: Vec<u8> = Vec::with_capacity(arr.entry_count as usize);
for _i in 0..arr.entry_count {
seen.push(0);
}
let mut used: u64 = 0;
let mut full: u64 = 0;
for i in 0..cap {
let sv: u32 = arr.slots[i as usize];
if sv != ARR_SLOT_EMPTY {
used += 1;
if sv != ARR_SLOT_TOMB {
let idx: u64 = (sv - 1) as u64;
assert!(idx < arr.entry_count);
assert_eq!(seen[idx as usize], 0);
seen[idx as usize] = 1;
let p: u64 = idx >> ARR_PAGE_SHIFT;
let s: u64 = idx & (ARR_PAGE_SIZE - 1);
assert!(arr.tag_pages[p as usize][s as usize] != ARR_TAG_DEAD);
full += 1;
}
}
}
assert_eq!(used, arr.used_slots);
assert_eq!(full, arr.live_count);
}
}
}

pub(crate) fn zero_counts(pool: &StrPool) -> Vec<u32> {
let mut c: Vec<u32> = Vec::with_capacity(pool.refs.len());
for _i in 0..pool.refs.len() as u64 {
c.push(0);
}
c
}

pub(crate) fn assert_balanced_one(arr: &AwkArray, pool: &StrPool, extra: &[Val]) -> Result<(), RuntimeError> {
let mut counts: Vec<u32> = zero_counts(pool);
check_arr_invariants(arr, &mut counts, true);
for i in 0..extra.len() as u64 {
let v: Val = extra[i as usize];
if v.has_str_id() && v.str_id().is_dyn() {
let si: u64 = v.str_id().index();
counts[si as usize] = counts[si as usize] + 1;
}
}
assert_str_pool_balanced(pool, &counts, false)?;
assert_eq!(pool.immortal_count, 0);
Ok(())
}

pub(crate) fn assert_balanced_empty_pool(pool: &StrPool) -> Result<(), RuntimeError> {
let counts: Vec<u32> = zero_counts(pool);
assert_str_pool_balanced(pool, &counts, false)?;
assert_eq!(pool.immortal_count, 0);
Ok(())
}

#[test]
fn array_basic_insert_get_overwrite_delete_and_key_edge_cases() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
assert_eq!(arr.len(), 0);
assert!(!arr.contains(b"missing", sip));
assert!(matches!(arr.get(b"missing", sip), None));
// Deleting from empty array is a no-op and does not bump clear_epoch.
arr.delete_key(&mut pool, b"missing", sip);
assert!(arr.len() == 0 && arr.entry_count == 0 && arr.clear_epoch == 0);
// Keys of every short length 0..=12 (exercises hash13_le and hash13).
let keys: &[Str] = &[Str::new(), Str::lit("a"), Str::lit("ab"), Str::lit("abc"), Str::lit("abcd"), Str::lit("abcde"), Str::lit("abcdef"), Str::lit("abcdefg"), Str::lit("abcdefgh"), Str::lit("abcdefghi"), Str::lit("abcdefghij"), Str::lit("abcdefghijk"), Str::lit("abcdefghijkl")];
for i in 0..keys.len() as u64 {
arr.set(&mut pool, keys[i as usize].as_bytes(), Val::int(i as i64 * 10), sip);
}
assert_eq!(arr.len(), keys.len() as u64);
assert_eq!(arr.str_id_pages.len() as u64, 0);
for i in 0..keys.len() as u64 {
assert!(arr.contains(keys[i as usize].as_bytes(), sip));
match arr.get(keys[i as usize].as_bytes(), sip) {
Some(v) => { assert!(v.is_int() && v.as_i64() == i as i64 * 10); },
None => { assert!(false); },
}
}
// Embedded NUL bytes stay distinct.
let mut k1: Bytes = Bytes::new();
rt::push_byte(&mut k1, 97);
rt::push_byte(&mut k1, 0);
rt::push_byte(&mut k1, 98);
let mut k2: Bytes = Bytes::new();
rt::push_byte(&mut k2, 97);
rt::push_byte(&mut k2, 0);
rt::push_byte(&mut k2, 99);
arr.set(&mut pool, &k1, Val::int(111), sip);
arr.set(&mut pool, &k2, Val::int(222), sip);
assert_eq!(arr.len(), keys.len() as u64 + 2);
assert!(arr.get(&k1, sip) == Some(Val::int(111)));
assert!(arr.get(&k2, sip) == Some(Val::int(222)));
// Delete absent key leaves counts intact.
let before_entries: u64 = arr.entry_count;
let before_used: u64 = arr.used_slots;
arr.delete_key(&mut pool, b"not_there", sip);
assert!(arr.entry_count == before_entries && arr.used_slots == before_used);
// Overwrite and re-read including MRU cache hit.
arr.set(&mut pool, b"abcd", Val::int(-42), sip);
assert!(arr.get(b"abcd", sip) == Some(Val::int(-42)));
assert!(arr.get(b"abcd", sip) == Some(Val::int(-42)));
// Delete all keys; final deletion at active_iters == 0 resets immediately.
arr.delete_key(&mut pool, &k1, sip);
arr.delete_key(&mut pool, &k2, sip);
for i in 0..keys.len() as u64 {
arr.delete_key(&mut pool, keys[i as usize].as_bytes(), sip);
assert!(!arr.contains(keys[i as usize].as_bytes(), sip));
}
assert_eq!(arr.len(), 0);
assert_eq!(arr.entry_count, 0);
assert_eq!(arr.used_slots, 0);
assert_eq!(arr.clear_epoch, 1);
match assert_balanced_one(&arr, &pool, &[]) { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_value_variants_str_id_pages_laziness_and_refcount_ownership() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
// Numeric, uninit, and STR_EMPTY keep str_id_pages unallocated.
arr.set(&mut pool, b"u", Val::uninit(), sip);
arr.set(&mut pool, b"i_min", Val::int(I53_MIN), sip);
arr.set(&mut pool, b"i_max", Val::int(I53_MAX), sip);
arr.set(&mut pool, b"neg0", Val::float(-0.0), sip);
arr.set(&mut pool, b"pos0", Val::float(0.0), sip);
arr.set(&mut pool, b"inf", Val::float(1.0 / 0.0), sip);
arr.set(&mut pool, b"nan", Val::float(f64::NAN), sip);
arr.set(&mut pool, b"empty_s", Val::str_val(STR_EMPTY), sip);
arr.set(&mut pool, b"rec", Val::rec_span(1, 7), sip);
assert_eq!(arr.str_id_pages.len() as u64, 0);
assert!(arr.get(b"u", sip) == Some(Val::uninit()));
assert!(arr.get(b"i_min", sip) == Some(Val::int(I53_MIN)));
assert!(arr.get(b"i_max", sip) == Some(Val::int(I53_MAX)));
match arr.get(b"neg0", sip) {
Some(v) => { assert!(v.is_float() && v.as_f64().to_bits() == (1u64 << 63)); },
None => { assert!(false); },
}
match arr.get(b"pos0", sip) {
Some(v) => { assert!(v.is_float() && v.as_f64().to_bits() == 0); },
None => { assert!(false); },
}
match arr.get(b"inf", sip) {
Some(v) => { assert!(v.is_float() && v.as_f64().is_infinite()); },
None => { assert!(false); },
}
match arr.get(b"nan", sip) {
Some(v) => { assert!(v.is_float() && v.as_f64().is_nan()); },
None => { assert!(false); },
}
assert!(arr.get(b"empty_s", sip) == Some(Val::str_val(STR_EMPTY)));
assert!(arr.get(b"rec", sip) == Some(Val::uninit()));
// Storing a non-empty dynamic string lazily allocates str_id_pages.
match 'try_12: {
let s1: Val = match alloc_str_val(&mut pool, b"hello world") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
let s2: Val = match alloc_str_val(&mut pool, b"second string") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
let sn: Val = match alloc_strnum_val(&mut pool, b" 3.25 ", 3.25) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
let c1: Val = Val::str_val(StrId::from_const(1));
arr.set(&mut pool, b"k1", s1, sip);
assert_eq!(arr.str_id_pages.len() as u64, 1);
arr.set(&mut pool, b"k2", s2, sip);
arr.set(&mut pool, b"kn", sn, sip);
arr.set(&mut pool, b"kc", c1, sip);
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
match arr.get(b"kn", sip) {
Some(v) => { assert!(v.is_strnum() && v.as_f64() == 3.25 && v.str_id() == sn.str_id()); },
None => { assert!(false); },
}
assert!(arr.get(b"kc", sip) == Some(c1));
// Self-assignment via copy_slot keeps refcount at 1 after overwrite.
let got_k1: Val = match arr.get(b"k1", sip) {
Some(v) => v,
None => Val::uninit(),
};
let dup_k1: Val = copy_slot(&mut pool, got_k1);
arr.set(&mut pool, b"k1", dup_k1, sip);
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
assert!(pool.dyn_slice(got_k1.str_id()) == b"hello world");
// Share one dynamic string across 25 keys + 1 local slot.
let mut shared: Val = match alloc_str_val(&mut pool, b"shared payload") { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
for i in 0..25u64 {
let kb: Bytes = make_key_bytes("sh_", i);
let copy_v: Val = copy_slot(&mut pool, shared);
arr.set(&mut pool, &kb, copy_v, sip);
}
assert_eq!(pool.refs[shared.str_id().index() as usize], 26);
match assert_balanced_one(&arr, &pool, &[shared]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
// Overwrite transitions: Str -> Int, Str -> Strnum, Strnum -> Float, Str -> STR_EMPTY, Str -> Uninit.
arr.set(&mut pool, b"k1", Val::int(7), sip);
let sn2: Val = match alloc_strnum_val(&mut pool, b"99", 99.0) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
arr.set(&mut pool, b"k2", sn2, sip);
arr.set(&mut pool, b"kn", Val::float(2.5), sip);
arr.set(&mut pool, b"sh_0", Val::str_val(STR_EMPTY), sip);
arr.set(&mut pool, b"sh_1", Val::uninit(), sip);
arr.delete_key(&mut pool, b"sh_2", sip);
arr.delete_key(&mut pool, b"kc", sip);
assert_eq!(pool.refs[shared.str_id().index() as usize], 23);
match assert_balanced_one(&arr, &pool, &[shared]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
// Clear releases all remaining array refs and retains empty page 0 for split reuse.
arr.clear(&mut pool);
assert!(arr.len() == 0 && arr.str_id_pages.len() == 1 && arr.str_id_pages[0].is_empty());
assert_eq!(pool.refs[shared.str_id().index() as usize], 1);
drop_slot(&mut pool, &mut shared);
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_get_or_vivify_and_add_num_semantics() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
// get_or_vivify inserts Uninit and increments len.
let v0: Val = arr.get_or_vivify(b"viv", sip);
assert!(v0.is_uninit());
assert_eq!(arr.len(), 1);
assert!(arr.contains(b"viv", sip));
// Calling get_or_vivify on an existing string returns it without retaining or overwriting.
match 'try_14: {
let sv: Val = match alloc_str_val(&mut pool, b"keep") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
arr.set(&mut pool, b"viv", sv, sip);
let v1: Val = arr.get_or_vivify(b"viv", sip);
assert!(v1 == sv);
assert_eq!(pool.refs[sv.str_id().index() as usize], 1);
// add_num on absent key, uninit + -0.0, float -0.0 + -0.0, int/float transitions, I53 overflow.
assert!(arr.add_num(&mut pool, b"cnt", 1.0, b"", &[], sip) == 1.0);
assert!(arr.get(b"cnt", sip) == Some(Val::int(1)));
assert!(arr.add_num(&mut pool, b"cnt", 0.5, b"", &[], sip) == 1.5);
assert!(arr.get(b"cnt", sip) == Some(Val::float(1.5)));
assert!(arr.add_num(&mut pool, b"cnt", 0.5, b"", &[], sip) == 2.0);
assert!(arr.get(b"cnt", sip) == Some(Val::int(2)));
let r_z: f64 = arr.add_num(&mut pool, b"z", -0.0, b"", &[], sip);
assert!(r_z == 0.0 && r_z.to_bits() == 0);
assert!(arr.get(b"z", sip) == Some(Val::int(0)));
arr.set(&mut pool, b"nz", Val::float(-0.0), sip);
let r_nz: f64 = arr.add_num(&mut pool, b"nz", -0.0, b"", &[], sip);
assert_eq!(r_nz.to_bits(), (1u64 << 63));
match arr.get(b"nz", sip) {
Some(v) => { assert!(v.is_float() && v.as_f64().to_bits() == (1u64 << 63)); },
None => { assert!(false); },
}
arr.set(&mut pool, b"big", Val::int(I53_MAX), sip);
let r_big: f64 = arr.add_num(&mut pool, b"big", 3.0, b"", &[], sip);
assert!(r_big == I53_MAX as f64 + 3.0);
match arr.get(b"big", sip) {
Some(v) => { assert!(v.is_float()); },
None => { assert!(false); },
}
// add_num on Strnum, dynamic Str, const Str, non-numeric Str, STR_EMPTY releases old StrId.
let sn: Val = match alloc_strnum_val(&mut pool, b"42.5", 42.5) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
arr.set(&mut pool, b"sn", sn, sip);
assert!(arr.add_num(&mut pool, b"sn", 7.5, b"", &[], sip) == 50.0);
assert!(arr.get(b"sn", sip) == Some(Val::int(50)));
let ds: Val = match alloc_str_val(&mut pool, b"  12.5xyz") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
arr.set(&mut pool, b"ds", ds, sip);
assert!(arr.add_num(&mut pool, b"ds", 2.5, b"", &[], sip) == 15.0);
assert!(arr.get(b"ds", sip) == Some(Val::int(15)));
let ns: Val = match alloc_str_val(&mut pool, b"nope") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
arr.set(&mut pool, b"ns", ns, sip);
assert!(arr.add_num(&mut pool, b"ns", 5.0, b"", &[], sip) == 5.0);
let consts: &[u8] = b"99abc";
let spans: &[ByteSpan] = &[ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 5 }];
arr.set(&mut pool, b"cs", Val::str_val(StrId::from_const(1)), sip);
assert!(arr.add_num(&mut pool, b"cs", 1.0, consts, spans, sip) == 100.0);
arr.set(&mut pool, b"es", Val::str_val(STR_EMPTY), sip);
assert!(arr.add_num(&mut pool, b"es", 3.0, b"", &[], sip) == 3.0);
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
arr.clear(&mut pool);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_14 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_rehash_and_12k_keys_with_strings_and_balanced_pool() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
let n: u64 = 12_000;
match 'try_15: {
for i in 0..n {
let kb: Bytes = make_key_bytes("key_", i);
let vb: Bytes = make_key_bytes("val_", i);
let v: Val = if (i & 1) == 0 {
match alloc_str_val(&mut pool, &vb) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
} else {
Val::int(i as i64)
};
arr.set(&mut pool, &kb, v, sip);
}
assert_eq!(arr.len(), n);
assert!(arr.slots.len() >= 16_384);
// Verify all 12k entries.
for i in 0..n {
let kb: Bytes = make_key_bytes("key_", i);
match arr.get(&kb, sip) {
Some(v) => if (i & 1) == 0 {
let vb: Bytes = make_key_bytes("val_", i);
assert!(v.is_str() && pool.dyn_slice(v.str_id()) == &vb);
} else {
assert!(v.is_int() && v.as_i64() == i as i64);
},
None => { assert!(false); },
}
}
// Delete two-thirds of keys, then trigger insert-side compaction.
for i in 0..n {
if i % 3 != 0 {
let kb: Bytes = make_key_bytes("key_", i);
arr.delete_key(&mut pool, &kb, sip);
}
}
assert_eq!(arr.len(), n / 3);
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
arr.clear(&mut pool);
assert_eq!(arr.len(), 0);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_crosses_65536_entry_page_boundary_and_key_chunk_boundaries() {
rt::testing::check(|| {
let sip: SipKey = test_sip_b();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
// Cross ARR_PAGE_SIZE (65,536) into a second page.
let n: u64 = ARR_PAGE_SIZE + 500;
for i in 0..n {
let kb: Bytes = make_key_bytes("p", i);
arr.set(&mut pool, &kb, Val::int(i as i64), sip);
}
assert_eq!(arr.len(), n);
assert_eq!(arr.key_pages.len() as u64, 2);
assert_eq!(arr.key_pages[0].len() as u64, ARR_PAGE_SIZE);
assert_eq!(arr.key_pages[1].len() as u64, 500);
assert_eq!(arr.str_id_pages.len() as u64, 0);
// Spot-check boundary entries.
let checks: &[u64] = &[0, 1, 65_535, 65_536, 65_537, n - 1];
for i in 0..checks.len() as u64 {
let k: u64 = checks[i as usize];
let kb: Bytes = make_key_bytes("p", k);
assert!(arr.get(&kb, sip) == Some(Val::int(k as i64)));
}
// Lazy iteration across the page boundary visits all `n` entries.
let (limit, epoch) = arr.iter_begin();
let mut cur: u64 = 0;
let mut visited: u64 = 0;
loop {
match arr.iter_next_idx(&mut cur, limit, epoch) {
Some(_) => { visited += 1; },
None => break,
}
}
arr.iter_end(&mut pool);
assert_eq!(visited, n);
// Clear drops huge slot table (> ARR_RETAIN_MAX_SLOTS) and trims extra pages.
arr.clear(&mut pool);
assert_eq!(arr.slots.len() as u64, 0);
assert_eq!(arr.key_pages.len() as u64, 1);
assert_eq!(arr.key_pages[0].len() as u64, 0);
// Key chunk rollover (> 1 MiB across many keys) plus an oversized (> 1 MiB) single key.
let mut big_val: Bytes = Bytes::with_capacity(8192);
for _i in 0u64..8192 {
rt::push_byte(&mut big_val, 120);
}
for i in 0..150u64 {
let mut kb: Bytes = make_key_bytes("c", i);
rt::push_bytes(&mut kb, &big_val);
arr.set(&mut pool, &kb, Val::int(i as i64), sip);
}
assert!(arr.key_chunks.len() >= 2);
let mut probe: Bytes = make_key_bytes("c", 149);
rt::push_bytes(&mut probe, &big_val);
assert!(arr.get(&probe, sip) == Some(Val::int(149)));
let mut huge: Bytes = Bytes::with_capacity(1_100_000);
for _i in 0u64..1_100_000 {
rt::push_byte(&mut huge, 121);
}
arr.set(&mut pool, &huge, Val::int(999), sip);
assert!(arr.get(&huge, sip) == Some(Val::int(999)));
arr.clear(&mut pool);
assert!(arr.key_chunks.len() == 1 && arr.key_chunks[0].is_empty());
// Single oversized chunk as chunk 0 is dropped rather than retained on clear.
let mut arr2: AwkArray = AwkArray::new();
arr2.set(&mut pool, &huge, Val::int(1), sip);
assert_eq!(arr2.key_chunks.len() as u64, 1);
arr2.clear(&mut pool);
assert_eq!(arr2.key_chunks.len() as u64, 0);
match assert_balanced_empty_pool(&pool) { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_for_in_copy_key_into_deletes_current_and_next_and_skips_reinserts() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
// Empty iteration.
let (el, ee) = arr.iter_begin();
assert!(el == 0 && arr.active_iters == 1);
let mut ecur: u64 = 0;
assert!(matches!(arr.iter_next_idx(&mut ecur, el, ee), None));
arr.iter_end(&mut pool);
assert!(arr.active_iters == 0 && arr.clear_epoch == ee);
match 'try_25: {
// Insert 10 keys including empty key.
match set_str(&mut arr, &mut pool, b"", b"empty", sip) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
for i in 1..10u64 {
let kb: Bytes = make_key_bytes("k", i);
match set_str(&mut arr, &mut pool, &kb, &kb, sip) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
}
assert_eq!(arr.len(), 10);
// copy_key_into clears prior buffer contents and safely handles OOB/empty.
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "stale_garbage".as_bytes());
arr.copy_key_into(0, &mut out);
assert_eq!(out.len() as u64, 0);
rt::push_bytes(&mut out, "stale".as_bytes());
arr.copy_key_into(999, &mut out);
assert_eq!(out.len() as u64, 0);
// Iterate: delete current even entries, delete "k9" on first step, reinsert "k2" after deleting it.
let (limit, epoch) = arr.iter_begin();
assert!(limit == 10 && arr.active_iters == 1);
let mut cur: u64 = 0;
let mut seen_k9: bool = false;
let mut seen_k2_count: u64 = 0;
let mut seen_count: u64 = 0;
loop {
match arr.iter_next_idx(&mut cur, limit, epoch) {
Some(idx) => {
assert!(idx < limit);
rt::push_bytes(&mut out, "DIRTY".as_bytes());
arr.copy_key_into(idx, &mut out);
seen_count += 1;
if seen_count == 1 {
arr.delete_key(&mut pool, b"k9", sip);
}
if &out == b"k9" {
seen_k9 = true;
}
if &out == b"k2" {
seen_k2_count += 1;
arr.delete_key(&mut pool, b"k2", sip);
// Reinsert during active loop: must land at idx >= limit and NOT be revisited.
match set_str(&mut arr, &mut pool, b"k2", b"k2_new", sip) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
} else if (idx & 1) == 0 {
let del_key: Bytes = rt::clone_vec(&out);
arr.delete_key(&mut pool, &del_key, sip);
// copy_key_into on newly dead slot returns empty without panicking.
rt::push_bytes(&mut out, "x".as_bytes());
arr.copy_key_into(idx, &mut out);
assert_eq!(out.len() as u64, 0);
}
},
None => break,
}
}
assert!(!seen_k9);
assert_eq!(seen_k2_count, 1);
// Original 10 minus k9 (deleted before visit) = 9 visits.
assert_eq!(seen_count, 9);
assert_eq!(arr.entry_count, 11);
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 0);
// Reinserted k2 has new value.
match arr.get(b"k2", sip) {
Some(v) => { assert!(v.is_str() && pool.dyn_slice(v.str_id()) == b"k2_new"); },
None => { assert!(false); },
}
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
arr.clear(&mut pool);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_25 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_for_in_deleting_final_live_element_never_compacts_or_clears_early() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
match 'try_28: {
match set_str(&mut arr, &mut pool, b"only", b"one", sip) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
let (limit, epoch) = arr.iter_begin();
assert!(limit == 1 && arr.active_iters == 1);
// Delete the FINAL live element while iterating.
arr.delete_key(&mut pool, b"only", sip);
assert_eq!(arr.len(), 0);
assert_eq!(arr.entry_count, 1);
assert_eq!(arr.clear_epoch, epoch);
assert_eq!(arr.active_iters, 1);
// Insert a brand-new element: must get entry_idx == 1 >= limit and NOT be visited.
match set_str(&mut arr, &mut pool, b"fresh", b"two", sip) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
assert_eq!(arr.entry_count, 2);
let mut cur: u64 = 0;
assert!(matches!(arr.iter_next_idx(&mut cur, limit, epoch), None));
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 0);
assert_eq!(arr.len(), 1);
assert!(arr.contains(b"fresh", sip));
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
// Deleting all without reinsert triggers deferred clear on iter_end.
let (limit2, epoch2) = arr.iter_begin();
arr.delete_key(&mut pool, b"fresh", sip);
assert_eq!(arr.len(), 0);
assert_eq!(arr.entry_count, 2);
assert_eq!(arr.clear_epoch, epoch2);
let mut cur2: u64 = 0;
assert!(matches!(arr.iter_next_idx(&mut cur2, limit2, epoch2), None));
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 0);
assert_eq!(arr.entry_count, 0);
assert_eq!(arr.used_slots, 0);
assert_eq!(arr.clear_epoch, epoch2 + 1);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_28 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_for_in_rehash_during_iteration_and_nested_deferred_compaction() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
match 'try_29: {
// Seed 200 entries.
for i in 0..200u64 {
let kb: Bytes = make_key_bytes("n_", i);
match set_str(&mut arr, &mut pool, &kb, &kb, sip) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
}
// Outer and inner nested iterators.
let (outer_lim, outer_ep) = arr.iter_begin();
let (inner_lim, inner_ep) = arr.iter_begin();
assert_eq!(arr.active_iters, 2);
assert!(outer_lim == 200 && inner_lim == 200);
// Delete 199 of 200 keys during inner loop (well above compaction threshold 1*2+64=66).
for i in 1..200u64 {
let kb: Bytes = make_key_bytes("n_", i);
arr.delete_key(&mut pool, &kb, sip);
}
assert_eq!(arr.len(), 1);
assert_eq!(arr.entry_count, 200);
// Inner iterator sees only index 0.
let mut icur: u64 = 0;
assert!(arr.iter_next_idx(&mut icur, inner_lim, inner_ep) == Some(0));
assert!(matches!(arr.iter_next_idx(&mut icur, inner_lim, inner_ep), None));
// Ending inner iterator drops active_iters to 1 -> MUST NOT compact yet!
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 1);
assert_eq!(arr.entry_count, 200);
// Force table rehash/growth while outer iterator is still active by inserting 1,000 keys.
let cap_before: u64 = arr.slots.len() as u64;
for i in 0..1_000u64 {
let kb: Bytes = make_key_bytes("add_", i);
arr.set(&mut pool, &kb, Val::int(i as i64), sip);
}
assert!(arr.slots.len() as u64 > cap_before);
// Entry indices remained append-only (no compaction during active rehash).
assert_eq!(arr.entry_count, 1_200);
// Delete the 1,000 newly inserted keys so compaction will trigger when outer ends.
for i in 0..1_000u64 {
let kb: Bytes = make_key_bytes("add_", i);
arr.delete_key(&mut pool, &kb, sip);
}
assert!(arr.entry_count == 1_200 && arr.len() == 1);
// Outer iterator sees only original surviving index 0.
let mut ocur: u64 = 0;
assert!(arr.iter_next_idx(&mut ocur, outer_lim, outer_ep) == Some(0));
assert!(matches!(arr.iter_next_idx(&mut ocur, outer_lim, outer_ep), None));
// Ending outer iterator drops active_iters to 0 -> deferred compaction runs and shrinks table!
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 0);
assert_eq!(arr.len(), 1);
assert_eq!(arr.entry_count, 1);
assert_eq!(arr.used_slots, 1);
assert_eq!(arr.slots.len() as u64, 16);
match arr.get(b"n_0", sip) {
Some(v) => { assert!(v.is_str() && pool.dyn_slice(v.str_id()) == b"n_0"); },
None => { assert!(false); },
}
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
// Compaction when only numeric entries survive drops str_id_pages back to empty.
arr.set(&mut pool, b"n_0", Val::int(42), sip);
for i in 0..100u64 {
let kb: Bytes = make_key_bytes("t_", i);
arr.set(&mut pool, &kb, Val::int(1), sip);
}
let (_, _) = arr.iter_begin();
for i in 0..100u64 {
let kb: Bytes = make_key_bytes("t_", i);
arr.delete_key(&mut pool, &kb, sip);
}
arr.iter_end(&mut pool);
assert!(arr.len() == 1 && arr.entry_count == 1);
assert_eq!(arr.str_id_pages.len() as u64, 0);
assert!(arr.get(b"n_0", sip) == Some(Val::int(42)));
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
arr.clear(&mut pool);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_29 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_clear_during_for_in_invalidates_open_iterators() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
match 'try_36: {
for i in 0..5u64 {
let kb: Bytes = make_key_bytes("m", i);
match set_str(&mut arr, &mut pool, &kb, b"v", sip) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
}
let (lim1, ep1) = arr.iter_begin();
let (lim2, ep2) = arr.iter_begin();
let mut cur1: u64 = 0;
let mut cur2: u64 = 0;
assert!(arr.iter_next_idx(&mut cur1, lim1, ep1) == Some(0));
// clear() bumps clear_epoch and releases all StrIds, preserving active_iters == 2.
arr.clear(&mut pool);
assert_eq!(arr.active_iters, 2);
assert_eq!(arr.clear_epoch, ep1 + 1);
assert_eq!(arr.len(), 0);
// Inserting a brand-new key at entry_idx 0 must NOT be seen by either invalidated iterator.
match set_str(&mut arr, &mut pool, b"after_clear", b"new", sip) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
assert_eq!(arr.entry_count, 1);
assert!(matches!(arr.iter_next_idx(&mut cur1, lim1, ep1), None));
assert!(matches!(arr.iter_next_idx(&mut cur2, lim2, ep2), None));
arr.iter_end(&mut pool);
arr.iter_end(&mut pool);
assert_eq!(arr.active_iters, 0);
assert!(arr.len() == 1 && arr.contains(b"after_clear", sip));
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
arr.clear(&mut pool);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_36 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_compaction_on_insert_churn_with_active_iters_zero() {
rt::testing::check(|| {
let sip: SipKey = test_sip_b();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
match 'try_38: {
match set_str(&mut arr, &mut pool, b"anchor", b"stay", sip) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
for round in 0..500u64 {
let kb: Bytes = make_key_bytes("churn_", round);
match set_str(&mut arr, &mut pool, &kb, b"tmp", sip) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
arr.delete_key(&mut pool, &kb, sip);
}
assert_eq!(arr.len(), 1);
// Compaction kept entry_count tightly bounded (never grew to 501).
assert!(arr.entry_count < 128);
assert!(arr.contains(b"anchor", sip));
match assert_balanced_one(&arr, &pool, &[]) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
arr.clear(&mut pool);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_38 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn array_keyed_sipkey_isolation_and_arraypool_reuse() {
rt::testing::check(|| {
let sip_a: SipKey = test_sip_a();
let sip_b: SipKey = test_sip_b();
let mut pool: StrPool = StrPool::new();
let mut a: AwkArray = AwkArray::new();
let mut b: AwkArray = AwkArray::new();
for i in 0..10u64 {
let kb: Bytes = make_key_bytes("iso_", i);
a.set(&mut pool, &kb, Val::int(i as i64), sip_a);
b.set(&mut pool, &kb, Val::int(i as i64), sip_b);
}
let mut diffs: u64 = 0;
for i in 0..a.slots.len() as u64 {
if a.slots[i as usize] != b.slots[i as usize] {
diffs += 1;
}
}
assert!(diffs > 0);
// ArrayPool alloc, populate, release, LIFO reuse, active_iters reset, OOB release.
match 'try_42: {
let mut ap: ArrayPool = ArrayPool::new();
let id0: u32 = ap.alloc();
let id1: u32 = ap.alloc();
assert!(id0 == 0 && id1 == 1);
let pv0: Val = match alloc_str_val(&mut pool, b"pooled0") { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
ap.arrays[id0 as u64 as usize].set(&mut pool, b"x", pv0, sip_a);
let pv1: Val = match alloc_str_val(&mut pool, b"pooled1") { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
ap.arrays[id1 as u64 as usize].set(&mut pool, b"y", pv1, sip_a);
let (_, _) = ap.arrays[id0 as u64 as usize].iter_begin();
assert_eq!(ap.arrays[id0 as u64 as usize].active_iters, 1);
ap.release(id0, &mut pool);
assert_eq!(ap.arrays[id0 as u64 as usize].len(), 0);
assert_eq!(ap.arrays[id0 as u64 as usize].active_iters, 0);
assert_eq!(ap.free_ids.len() as u64, 1);
let reused: u32 = ap.alloc();
assert_eq!(reused, id0);
assert_eq!(ap.arrays[reused as u64 as usize].len(), 0);
assert!(ap.arrays[reused as u64 as usize].clear_epoch >= 1);
// Release OOB id is a safe no-op.
ap.release(999, &mut pool);
assert_eq!(ap.free_ids.len() as u64, 0);
// Reused array works cleanly with a different SipKey after clear.
let pv2: Val = match alloc_str_val(&mut pool, b"other_sip") { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
ap.arrays[reused as u64 as usize].set(&mut pool, b"z", pv2, sip_b);
assert!(ap.arrays[reused as u64 as usize].contains(b"z", sip_b));
// Extra unmatched iter_end at active_iters == 0 is a safe no-op.
ap.arrays[reused as u64 as usize].iter_end(&mut pool);
assert_eq!(ap.arrays[reused as u64 as usize].active_iters, 0);
ap.release(reused, &mut pool);
ap.release(id1, &mut pool);
assert_eq!(ap.free_ids.len() as u64, 2);
match assert_balanced_empty_pool(&pool) { Ok(v) => v, Err(e) => break 'try_42 Err(e) }
Ok(())
} { Ok(()) => {}, Err(RuntimeError { .. }) => { assert!(false); }, };
Ok(())
});
}

#[test]
fn awkarray_add_int_at_i53_max_boundary_and_float_transition() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
// Uninit entry: negative and > I53_MAX fail without mutating tag; 0 and positive succeed.
let iu: u64 = arr.ensure_entry_h(b"u", 0, sip);
assert!(!arr.add_int_at(iu, -1));
assert!(!arr.add_int_at(iu, I53_MAX + 1));
assert_eq!(arr.tag_pages[0][iu as usize], ARR_TAG_UNINIT);
assert!(arr.add_int_at(iu, 0));
assert!(arr.get(b"u", sip) == Some(Val::int(0)));
assert!(arr.add_int_at(iu, 7));
assert!(arr.get(b"u", sip) == Some(Val::int(7)));
assert!(!arr.add_int_at(iu, -1));
assert!(arr.get(b"u", sip) == Some(Val::int(7)));
// I53_MAX - 1 (9_007_199_254_740_991) -> I53_MAX (9_007_199_254_740_992) -> reject overflow -> float.
let near: i64 = 9_007_199_254_740_991;
assert_eq!(near + 1, I53_MAX);
let ib: u64 = arr.ensure_entry_h(b"b", 0, sip);
assert!(arr.add_int_at(ib, near));
assert!(arr.get(b"b", sip) == Some(Val::int(near)));
assert!(!arr.add_int_at(ib, 2));
assert!(arr.get(b"b", sip) == Some(Val::int(near)));
assert!(arr.add_int_at(ib, 1));
assert!(arr.get(b"b", sip) == Some(Val::int(I53_MAX)));
assert!(arr.add_int_at(ib, 0));
assert!(arr.get(b"b", sip) == Some(Val::int(I53_MAX)));
assert!(!arr.add_int_at(ib, 1));
assert!(!arr.add_int_at(ib, 2));
assert!(arr.get(b"b", sip) == Some(Val::int(I53_MAX)));
let r_flt: f64 = arr.add_num_at(&mut pool, ib, 2.0, b"", &[]);
assert!(r_flt == 9_007_199_254_740_994.0);
assert_eq!(arr.tag_pages[0][ib as usize], ARR_TAG_FLOAT);
assert!(!arr.add_int_at(ib, 1));
// String slot returns false without mutating value.
let sv: Val = alloc_str_val(&mut pool, b"12")?;
let is_idx: u64 = arr.ensure_entry_h(b"s", 0, sip);
arr.set(&mut pool, b"s", sv, sip);
assert!(!arr.add_int_at(is_idx, 1));
assert_eq!(arr.tag_pages[0][is_idx as usize], ARR_TAG_STR);
arr.clear(&mut pool);
assert_balanced_empty_pool(&pool)?;
Ok(())
});
}

#[test]
fn w33arr_uncompacted_rebuild_during_active_iteration_preserves_live_entries_and_clears_tombstones() {
rt::testing::check(|| {
let sip: SipKey = test_sip_a();
let mut pool: StrPool = StrPool::new();
let mut arr: AwkArray = AwkArray::new();
arr.set(&mut pool, b"keep", Val::int(42), sip);
let _ = arr.iter_begin();
for i in 0u64..2000 {
let k: Str = rt::text(&[&"k", &i]);
arr.set(&mut pool, k.as_bytes(), Val::int(i as i64), sip);
arr.delete_key(&mut pool, k.as_bytes(), sip);
}
arr.iter_end(&mut pool);
assert_eq!(arr.live_count, 1);
assert!(arr.used_slots <= arr.slots.len() as u64);
assert!(arr.get(b"keep", sip) == Some(Val::int(42)));
assert!(matches!(arr.get(b"k0", sip), None));
arr.clear(&mut pool);
assert_balanced_empty_pool(&pool)?;
Ok(())
});
}

pub(crate) fn exercise_array_zero_alloc(array: &mut AwkArray, unlink_array: &mut AwkArray, pool: &mut StrPool, sip: SipKey, beta_value: Val, delta_hash: u64, beta_hash: u64, miss_hash: u64, first_hash: u64, first_value: Val, second_value: Val) -> (Option<Val>, Option<Val>) {
let _budget = AllocBudget::new(0);
assert!(parse_canonical_split_idx(b"3", 3) == Some(2));
assert!(parse_canonical_split_idx(b"12", 12) == Some(11));
assert!(matches!(parse_canonical_split_idx(b"13", 12), None));
assert!(matches!(parse_canonical_split_idx(b"012", 12), None));
assert!(matches!(parse_canonical_split_idx(b"0", 12), None));
assert!(matches!(parse_canonical_split_idx(b"2x", 12), None));
assert_eq!(table_cap_for(0), ARR_MIN_SLOTS);
assert_eq!(table_cap_for(11), ARR_MIN_SLOTS * 2);
assert_eq!(table_cap_for(100), ARR_MIN_SLOTS * 16);
assert_eq!(array.len(), 3);
array.set_last_idx(1);
assert!(array.has_last && array.last_idx == 1 && array.last_hash == 0);
assert!(!array.has_last_slot && array.last_key_len == 4 && array.last_key_b0 == b'b');
array.set_last_idx(9);
assert!(array.has_last && array.last_idx == 9);
assert!(array.last_key_len == 0 && array.last_key_b0 == 0);
assert!(array.contains(b"delta", sip));
assert!(array.contains_h(b"delta", delta_hash, sip));
assert!(array.contains_h(b"beta", beta_hash, sip));
assert!(array.contains(b"alpha", sip));
assert!(!array.contains(b"gamma", sip));
assert!(!array.contains(b"absent", sip));
assert!(!array.contains_h(b"absent", miss_hash, sip));
assert!(array.get(b"delta", sip) == Some(Val::int(4)));
assert!(array.get(b"beta", sip) == Some(beta_value));
assert!(matches!(array.get(b"absent", sip), None));
let (limit, epoch) = array.iter_begin();
assert!(limit == 4 && epoch == array.clear_epoch && array.active_iters == 1);
let mut stale_cursor: u64 = 0;
assert!(matches!(array.iter_next_idx(&mut stale_cursor, limit, epoch + 1), None));
assert_eq!(stale_cursor, 0);
let mut cursor: u64 = 0;
assert!(array.iter_next_idx(&mut cursor, limit, epoch) == Some(0));
assert_eq!(cursor, 1);
assert!(array.iter_next_idx(&mut cursor, limit, epoch) == Some(1));
assert_eq!(cursor, 2);
assert!(array.iter_next_idx(&mut cursor, limit, epoch) == Some(3));
assert_eq!(cursor, 4);
assert!(matches!(array.iter_next_idx(&mut cursor, limit, epoch), None));
array.iter_end(pool);
assert_eq!(array.active_iters, 0);
assert_eq!(array.entry_count, 4);
assert_eq!(unlink_array.str_id_pages.len() as u64, 1);
assert_eq!(unlink_array.str_id_pages[0].len() as u64, 2);
let second_removed = unlink_array.unlink_key_h(b"second", 0, sip);
assert!(second_removed == Some(second_value));
assert_eq!(unlink_array.len(), 1);
assert!(!unlink_array.has_last);
assert!(matches!(unlink_array.unlink_key_h(b"absent", 0, sip), None));
let first_removed = unlink_array.unlink_key_h(b"first", first_hash, sip);
assert!(first_removed == Some(first_value));
assert_eq!(unlink_array.len(), 0);
assert!(unlink_array.str_id_pages[0][0] == STR_EMPTY);
assert!(unlink_array.str_id_pages[0][1] == STR_EMPTY);
(first_removed, second_removed)
}

#[test]
fn bawk2_array_entry_points_perform_zero_heap_allocations() {
rt::testing::check(|| {
let sip = test_sip_a();
let mut pool = StrPool::new();
let mut array = AwkArray::new();
let mut unlink_array = AwkArray::new();
let beta_value: Val = alloc_str_val(&mut pool, b"beta")?;
array.set(&mut pool, b"alpha", Val::int(1), sip);
array.set(&mut pool, b"beta", beta_value, sip);
array.set(&mut pool, b"gamma", Val::int(3), sip);
array.set(&mut pool, b"delta", Val::int(4), sip);
array.delete_key(&mut pool, b"gamma", sip);
let delta_hash = awk_hash_key(b"delta", sip);
let beta_hash = awk_hash_key(b"beta", sip);
let miss_hash = awk_hash_key(b"absent", sip);
let first_id = pool.alloc_bytes(b"first")?;
let second_id = pool.alloc_bytes(b"second")?;
let first_value = Val::str_val(first_id);
let second_value = Val::str_val(second_id);
unlink_array.set(&mut pool, b"first", first_value, sip);
unlink_array.set(&mut pool, b"second", second_value, sip);
let first_hash = awk_hash_key(b"first", sip);
let (first_removed, second_removed) = exercise_array_zero_alloc(&mut array, &mut unlink_array, &mut pool, sip, beta_value, delta_hash, beta_hash, miss_hash, first_hash, first_value, second_value);
assert!(first_id.index() < pool.refs.len() as u64);
assert!(second_id.index() < pool.refs.len() as u64);
assert_eq!(pool.refs[first_id.index() as usize], 1);
if let Some(removed) = first_removed {
let mut slot = removed;
drop_slot(&mut pool, &mut slot);
}
assert_eq!(pool.refs[first_id.index() as usize], 0);
assert_eq!(pool.refs[second_id.index() as usize], 1);
if let Some(removed) = second_removed {
let mut slot = removed;
drop_slot(&mut pool, &mut slot);
}
assert_eq!(pool.refs[second_id.index() as usize], 0);
array.clear(&mut pool);
unlink_array.clear(&mut pool);
assert_balanced_empty_pool(&pool)?;
Ok(())
});
}
