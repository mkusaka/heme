//! `apps/bawk2/vm/arrays.blood`.
use crate::*;

// ============================================================================
// Lazy `ENVIRON` & Array Resolution
// ============================================================================
pub(crate) fn vm_ensure_environ_loaded(vm: &mut Vm) {
if vm.environ_loaded {
return;
}
vm.environ_loaded = true;
if vm.safe_mode {
return;
}
for entry in rt::sys::env::vars_bytes().iter() {
let k = &entry.key[..];
if !{ let sip = vm.sip_key; vm.environ_arr.contains(k, sip) } && !{ let sip = vm.sip_key; vm.environ_deleted.contains(k, sip) } {
let v_res: Option<Val> = materialize_bytes(&mut vm.str_pool, &entry.value, true).ok();
if let Some(v) = v_res {
{ let sip = vm.sip_key; vm.environ_arr.set(&mut vm.str_pool, k, v, sip) };
}
}
}
}

/// Resolves `(arr_kind, slot)` in `slot_base` to a canonical `VarRoot`, allocating an `OwnedArr`
/// when a local `Uninit` or `UnresolvedArg` is committed as an array.
pub(crate) fn vm_resolve_arr_root(vm: &mut Vm, ak: u8, slot: u32, slot_base: u64) -> Result<VarRoot, RuntimeError> {
if ak == VM_ARR_GLOBAL {
return Ok(VarRoot::Global(slot));
}
if ak == VM_ARR_ARGV {
return Ok(VarRoot::BuiltinArgv);
}
if ak == VM_ARR_ENVIRON {
return Ok(VarRoot::BuiltinEnviron);
}
let abs: u64 = slot_base + slot as u64;
match vm.local_slots[abs as usize] {
LocalSlot::OwnedArr(..) => Ok(VarRoot::Local(abs as u32)),
LocalSlot::AliasArr(root) => Ok(root),
LocalSlot::Scalar => Err(RuntimeError { msg: Str::lit("attempt to use scalar in an array context"), safe: false }),
LocalSlot::Uninit => {
let id: u32 = vm.array_pool.alloc();
vm.local_slots[abs as usize] = LocalSlot::OwnedArr(id);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize]);
Ok(VarRoot::Local(abs as u32))
},
LocalSlot::UnresolvedArg(root) => {
let mut cur_root: VarRoot = root;
loop {
match cur_root {
VarRoot::Local(rabs_u32) => {
let rabs: u64 = rabs_u32 as u64;
match vm.local_slots[rabs as usize] {
LocalSlot::Uninit => {
let id: u32 = vm.array_pool.alloc();
vm.local_slots[rabs as usize] = LocalSlot::OwnedArr(id);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[rabs as usize]);
vm.local_slots[abs as usize] = LocalSlot::AliasArr(cur_root);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize]);
return Ok(cur_root);
},
LocalSlot::OwnedArr(..) => {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(cur_root);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize]);
return Ok(cur_root);
},
LocalSlot::AliasArr(r2) => {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(r2);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize]);
return Ok(r2);
},
LocalSlot::UnresolvedArg(r2) => {
cur_root = r2;
},
LocalSlot::Scalar => return Err(RuntimeError { msg: Str::lit("attempt to use scalar in an array context"), safe: false }),
}
},
VarRoot::BuiltinArgv | VarRoot::BuiltinEnviron => {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(cur_root);
drop_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize]);
return Ok(cur_root);
},
VarRoot::Global(..) => {
return Err(RuntimeError { msg: Str::lit("attempt to use scalar in an array context"), safe: false });
},
}
}
},
}
}

/// Returns whether `root` (from an `UnresolvedArg`) currently resolves to a committed array,
/// mirroring `vm_resolve_arr_root` without mutating slots or allocating.
pub(crate) fn vm_local_root_is_arr(vm: &Vm, root: VarRoot) -> bool {
let mut cur_root: VarRoot = root;
loop {
match cur_root {
VarRoot::Local(abs) => match vm.local_slots[abs as u64 as usize] {
LocalSlot::OwnedArr(..) | LocalSlot::AliasArr(..) => return true,
LocalSlot::UnresolvedArg(r2) => {
cur_root = r2;
},
LocalSlot::Scalar | LocalSlot::Uninit => return false,
},
VarRoot::BuiltinArgv | VarRoot::BuiltinEnviron => return true,
VarRoot::Global(..) => return false,
}
}
}

#[inline]
pub(crate) fn vm_require_local_scalar(vm: &mut Vm, slot_base: u64, tgt_slot: u32) -> Result<u64, RuntimeError> {
let abs: u64 = slot_base + tgt_slot as u64;
if { let slot = vm.local_slots[abs as usize]; vm_local_slot_is_arr(vm, slot) } {
return Err(RuntimeError { msg: Str::lit("attempt to use array in a scalar context"), safe: false });
}
vm.local_slots[abs as usize] = LocalSlot::Scalar;
Ok(abs)
}

pub(crate) fn vm_local_slot_is_arr(vm: &Vm, slot: LocalSlot) -> bool {
match slot {
LocalSlot::Scalar | LocalSlot::Uninit => false,
LocalSlot::OwnedArr(..) | LocalSlot::AliasArr(..) => true,
LocalSlot::UnresolvedArg(root) => vm_local_root_is_arr(vm, root),
}
}

/// Maps a committed `VarRoot` to `(tag, pool_idx)`: `0=globals_arr`, `1=array_pool`, `2=argv`, `3=environ`.
pub(crate) fn vm_root_to_storage(vm: &Vm, root: VarRoot) -> Result<(u8, u64), RuntimeError> {
match root {
VarRoot::Global(id) => Ok((0, id as u64)),
VarRoot::BuiltinArgv => Ok((2, 0)),
VarRoot::BuiltinEnviron => Ok((3, 0)),
VarRoot::Local(abs) => match vm.local_slots[abs as u64 as usize] {
LocalSlot::OwnedArr(id) => Ok((1, id as u64)),
_ => Err(RuntimeError { msg: Str::lit("internal error: unresolved local array root"), safe: false }),
},
}
}

// Integer stack formatting is shared from `fmt_i64_stack` in `value.blood`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArrKeyOp {
Ensure,
Contains,
Unlink,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ArrKeyRes {
Idx(u64),
Found(bool),
Removed(Option<Val>),
}

#[inline(always)]
pub(crate) fn vm_arr_apply_key(arr: &mut AwkArray, op: ArrKeyOp, key: &[u8], pre_h: u64, sip: SipKey) -> (ArrKeyRes, u64) {
let can_cache: bool = pre_h == 0 && !arr.split_keys;
match op {
ArrKeyOp::Ensure => {
let eidx: u64 = arr.ensure_entry_h(key, pre_h, sip);
let ch: u64 = if can_cache && arr.has_last && arr.last_hash != 0 {
arr.last_hash
} else {
0
};
(ArrKeyRes::Idx(eidx), ch)
},
ArrKeyOp::Contains => {
let hit: bool = arr.contains_h(key, pre_h, sip);
let ch: u64 = if hit && can_cache && arr.has_last && arr.last_hash != 0 {
arr.last_hash
} else {
0
};
(ArrKeyRes::Found(hit), ch)
},
ArrKeyOp::Unlink => (ArrKeyRes::Removed(arr.unlink_key_h(key, pre_h, sip)), 0),
}
}

pub(crate) fn vm_arr_key_op(vm: &mut Vm, tag: u8, id: u64, op: ArrKeyOp, kv: Val) -> ArrKeyRes {
let (live_count, split_keys): (u64, bool) = if tag == 0 {
(vm.globals_arr[id as usize].live_count, vm.globals_arr[id as usize].split_keys)
} else if tag == 1 {
(vm.array_pool.arrays[id as usize].live_count, vm.array_pool.arrays[id as usize].split_keys)
} else {
(vm.argv_arr.live_count, vm.argv_arr.split_keys)
};
if live_count == 0 {
match op {
ArrKeyOp::Contains => return ArrKeyRes::Found(false),
ArrKeyOp::Unlink => return ArrKeyRes::Removed(None),
ArrKeyOp::Ensure => {},
}
}
let mut ibuf: [u8; 24] = [0u8; 24];
let mut pre_h: u64 = 0;
let mut cache_fk: u32 = 0;
let key: &[u8] = if kv.is_rec_span() {
let fk: u32 = kv.id;
if fk == 0 {
if let Some(rv) = vm.rec.rec0_val {
vm.scratch_a.clear();
{ let enc = vm.enc; write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut vm.scratch_a, &vm.convfmt, enc) };
&vm.scratch_a[..]
} else {
vm_ensure_rec0_ready(vm);
vm_rec0_slice(&vm.rec, &*vm.reader.buf)
}
} else {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (fk - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
b""
} else {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
vm.scratch_a.clear();
{ let v = vm.rec.mod_fields[fr.mod_idx() as u64 as usize]; let enc = vm.enc; write_val_str_into(v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut vm.scratch_a, &vm.convfmt, enc) };
&vm.scratch_a[..]
} else {
if !matches!(op, ArrKeyOp::Unlink) {
cache_fk = fk;
if vm.rec.last_hash_val != 0 && vm.rec.last_hash_fk == fk {
pre_h = vm.rec.last_hash_val;
}
}
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
}
}
}
}
} else if kv.has_str_id() {
let sid: StrId = kv.str_id();
if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
if !split_keys {
pre_h = { let sip = vm.sip_key; let seed_tag = vm.sip_tag; vm.str_pool.hash_dyn(sid, sip, seed_tag) };
}
vm.str_pool.dyn_slice(sid)
}
} else if kv.is_int() {
let st: u64 = fmt_i64_stack(kv.as_i64(), &mut ibuf);
&ibuf[st as usize..24]
} else if kv.is_uninit() {
b""
} else {
vm.scratch_a.clear();
{ let enc = vm.enc; write_val_str_into(kv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut vm.scratch_a, &vm.convfmt, enc) };
&vm.scratch_a[..]
};
let (res, ch) = if tag == 0 {
{ let sip = vm.sip_key; vm_arr_apply_key(&mut vm.globals_arr[id as usize], op, key, pre_h, sip) }
} else if tag == 1 {
{ let sip = vm.sip_key; vm_arr_apply_key(&mut vm.array_pool.arrays[id as usize], op, key, pre_h, sip) }
} else {
{ let sip = vm.sip_key; vm_arr_apply_key(&mut vm.argv_arr, op, key, pre_h, sip) }
};
if cache_fk != 0 && ch != 0 {
vm.rec.last_hash_fk = cache_fk;
vm.rec.last_hash_val = ch;
}
res
}

#[inline]
pub(crate) fn vm_arr_key_ensure(vm: &mut Vm, tag: u8, id: u64, kv: Val) -> u64 {
match vm_arr_key_op(vm, tag, id, ArrKeyOp::Ensure, kv) {
ArrKeyRes::Idx(v) => v,
_ => 0,
}
}

#[inline]
pub(crate) fn vm_arr_key_contains(vm: &mut Vm, tag: u8, id: u64, kv: Val) -> bool {
match vm_arr_key_op(vm, tag, id, ArrKeyOp::Contains, kv) {
ArrKeyRes::Found(v) => v,
_ => false,
}
}

#[inline]
pub(crate) fn vm_arr_key_unlink(vm: &mut Vm, tag: u8, id: u64, kv: Val) -> Option<Val> {
match vm_arr_key_op(vm, tag, id, ArrKeyOp::Unlink, kv) {
ArrKeyRes::Removed(v) => v,
_ => None,
}
}

pub(crate) fn vm_arr_get_vivify(vm: &mut Vm, tag: u8, id: u64, key: &[u8]) -> Val {
if tag == 3 {
vm_ensure_environ_loaded(vm);
{ let sip = vm.sip_key; vm.environ_deleted.delete_key(&mut vm.str_pool, key, sip) };
let v: Val = { let sip = vm.sip_key; vm.environ_arr.get_or_vivify(key, sip) };
return copy_slot(&mut vm.str_pool, v);
}
let v: Val = if tag == 0 {
{ let sip = vm.sip_key; vm.globals_arr[id as usize].get_or_vivify(key, sip) }
} else if tag == 1 {
{ let sip = vm.sip_key; vm.array_pool.arrays[id as usize].get_or_vivify(key, sip) }
} else {
{ let sip = vm.sip_key; vm.argv_arr.get_or_vivify(key, sip) }
};
copy_slot(&mut vm.str_pool, v)
}

pub(crate) fn vm_arr_set(vm: &mut Vm, tag: u8, id: u64, key: &[u8], owned_val: Val) {
if tag == 3 {
{ let sip = vm.sip_key; vm.environ_deleted.delete_key(&mut vm.str_pool, key, sip) };
{ let sip = vm.sip_key; vm.environ_arr.set(&mut vm.str_pool, key, owned_val, sip) };
return;
}
if tag == 0 {
{ let sip = vm.sip_key; vm.globals_arr[id as usize].set(&mut vm.str_pool, key, owned_val, sip) }
} else if tag == 1 {
{ let sip = vm.sip_key; vm.array_pool.arrays[id as usize].set(&mut vm.str_pool, key, owned_val, sip) }
} else {
{ let sip = vm.sip_key; vm.argv_arr.set(&mut vm.str_pool, key, owned_val, sip) }
}
}

pub(crate) fn vm_arr_add(vm: &mut Vm, tag: u8, id: u64, key: &[u8], delta: f64) {
if tag == 3 {
vm_ensure_environ_loaded(vm);
{ let sip = vm.sip_key; vm.environ_deleted.delete_key(&mut vm.str_pool, key, sip) };
let _ = { let sip = vm.sip_key; vm.environ_arr.add_num(&mut vm.str_pool, key, delta, &vm.prog.str_blob, &vm.prog.str_spans, sip) };
return;
}
if tag == 0 {
let _ = { let sip = vm.sip_key; vm.globals_arr[id as usize].add_num(&mut vm.str_pool, key, delta, &vm.prog.str_blob, &vm.prog.str_spans, sip) };
} else if tag == 1 {
let _ = { let sip = vm.sip_key; vm.array_pool.arrays[id as usize].add_num(&mut vm.str_pool, key, delta, &vm.prog.str_blob, &vm.prog.str_spans, sip) };
} else {
let _ = { let sip = vm.sip_key; vm.argv_arr.add_num(&mut vm.str_pool, key, delta, &vm.prog.str_blob, &vm.prog.str_spans, sip) };
}
}

pub(crate) fn vm_arr_contains(vm: &mut Vm, tag: u8, id: u64, key: &[u8]) -> bool {
if tag == 3 {
vm_ensure_environ_loaded(vm);
return { let sip = vm.sip_key; vm.environ_arr.contains(key, sip) };
}
if tag == 0 {
{ let sip = vm.sip_key; vm.globals_arr[id as usize].contains(key, sip) }
} else if tag == 1 {
{ let sip = vm.sip_key; vm.array_pool.arrays[id as usize].contains(key, sip) }
} else {
{ let sip = vm.sip_key; vm.argv_arr.contains(key, sip) }
}
}

pub(crate) fn vm_arr_delete(vm: &mut Vm, tag: u8, id: u64, key: &[u8]) {
if tag == 3 {
{ let new_val = Val::int(1); let sip = vm.sip_key; vm.environ_deleted.set(&mut vm.str_pool, key, new_val, sip) };
{ let sip = vm.sip_key; vm.environ_arr.delete_key(&mut vm.str_pool, key, sip) };
return;
}
if tag == 0 {
{ let sip = vm.sip_key; vm.globals_arr[id as usize].delete_key(&mut vm.str_pool, key, sip) }
} else if tag == 1 {
{ let sip = vm.sip_key; vm.array_pool.arrays[id as usize].delete_key(&mut vm.str_pool, key, sip) }
} else {
{ let sip = vm.sip_key; vm.argv_arr.delete_key(&mut vm.str_pool, key, sip) }
}
}

pub(crate) fn vm_arr_clear(vm: &mut Vm, tag: u8, id: u64) {
if tag == 3 {
vm.environ_loaded = true;
vm.environ_deleted.clear(&mut vm.str_pool);
vm.environ_arr.clear(&mut vm.str_pool);
return;
}
if tag == 0 {
vm.globals_arr[id as usize].clear(&mut vm.str_pool);
} else if tag == 1 {
vm.array_pool.arrays[id as usize].clear(&mut vm.str_pool);
} else {
vm.argv_arr.clear(&mut vm.str_pool);
}
}

pub(crate) fn vm_arr_len(vm: &mut Vm, tag: u8, id: u64) -> u64 {
if tag == 3 {
vm_ensure_environ_loaded(vm);
return vm.environ_arr.len();
}
if tag == 0 {
vm.globals_arr[id as usize].len()
} else if tag == 1 {
vm.array_pool.arrays[id as usize].len()
} else {
vm.argv_arr.len()
}
}

pub(crate) fn vm_iter_end_one(vm: &mut Vm, it: ForInIter) {
let st_opt: Option<(u8, u64)> = vm_root_to_storage(vm, it.arr).ok();
if let Some((tag, id)) = st_opt {
if tag == 0 {
vm.globals_arr[id as usize].iter_end(&mut vm.str_pool);
} else if tag == 1 {
vm.array_pool.arrays[id as usize].iter_end(&mut vm.str_pool);
} else if tag == 2 {
vm.argv_arr.iter_end(&mut vm.str_pool);
} else {
vm.environ_arr.iter_end(&mut vm.str_pool);
}
}
}

pub(crate) fn vm_unwind_iters_to(vm: &mut Vm, target_len: u64) {
while vm.iters.len() as u64 > target_len {
let last: u64 = vm.iters.len() as u64 - 1;
let it: ForInIter = vm.iters[last as usize];
vm.iters.truncate(last as usize);
vm_iter_end_one(vm, it);
}
}

pub(crate) fn vm_release_locals_to(vm: &mut Vm, target_len: u64) {
let mut i: u64 = vm.local_slots.len() as u64;
while i > target_len {
i -= 1;
if let LocalSlot::OwnedArr(id) = vm.local_slots[i as usize] {
vm.array_pool.release(id, &mut vm.str_pool);
}
drop_slot(&mut vm.str_pool, &mut vm.local_vals[i as usize]);
}
vm.local_slots.truncate(target_len as usize);
vm.local_vals.truncate(target_len as usize);
}

pub(crate) fn vm_release_vregs_to(vm: &mut Vm, target_len: u64) {
let mut i: u64 = vm.v_regs.len() as u64;
while i > target_len {
i -= 1;
vm_drop_vreg(vm, i);
}
vm.v_regs.truncate(target_len as usize);
}

pub(crate) fn vm_unwind_all(vm: &mut Vm) {
vm_unwind_iters_to(vm, 0);
vm_release_locals_to(vm, 0);
{ let target_len = vm.prog.main_n_v as u64; vm_release_vregs_to(vm, target_len) };
vm.i_regs.truncate(vm.prog.main_n_i as u64 as usize);
vm.f_regs.truncate(vm.prog.main_n_f as u64 as usize);
vm.frames.clear();
}

pub(crate) fn vm_clear_top_vregs(vm: &mut Vm) {
for i in 0..vm.v_regs.len() as u64 {
vm_drop_vreg(vm, i);
}
vm.live_rec_spans = 0;
vm.rec_span_mask = 0;
}
