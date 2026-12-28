//! `apps/bawk2/vm/mem.blood`.
use crate::*;

#[inline(never)]
pub(crate) fn vm_op_ldl(vm: &mut Vm, d_abs: u64, abs: u64, flags: u8) -> bool {
match vm.local_slots[abs as usize] {
LocalSlot::OwnedArr(..) | LocalSlot::AliasArr(..) => vm_fail_msg_bool(vm, "attempt to use array in a scalar context"),
LocalSlot::Uninit => {
vm.local_slots[abs as usize] = LocalSlot::Scalar;
vm_set_vreg(vm, d_abs, Val::uninit());
true
},
LocalSlot::Scalar => {
let v = if (flags & LOAD_TAKE) != 0 {
move_slot(&mut vm.local_vals[abs as usize])
} else {
{ let src = vm.local_vals[abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm_set_vreg(vm, d_abs, v);
true
},
LocalSlot::UnresolvedArg(root) => {
if vm_local_root_is_arr(vm, root) {
return vm_fail_msg_bool(vm, "attempt to use array in a scalar context");
}
vm.local_slots[abs as usize] = LocalSlot::Scalar;
let v = if (flags & LOAD_TAKE) != 0 {
move_slot(&mut vm.local_vals[abs as usize])
} else {
{ let src = vm.local_vals[abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm_set_vreg(vm, d_abs, v);
true
},
}
}

/// Reads a local slot's current scalar value without committing `Uninit` / `UnresolvedArg`
/// or trapping on arrays; paired with `ARG_KIND_LOCAL` snapshot binding in `vm_op_call`.
#[cold]
pub(crate) fn vm_op_ldl_peek(vm: &mut Vm, d_abs: u64, abs: u64) {
match vm.local_slots[abs as usize] {
LocalSlot::Scalar => {
let v: Val = { let src = vm.local_vals[abs as usize]; copy_slot(&mut vm.str_pool, src) };
vm_set_vreg(vm, d_abs, v);
},
LocalSlot::UnresolvedArg(root) => {
let v: Val = if vm_local_root_is_arr(vm, root) {
Val::uninit()
} else {
{ let src = vm.local_vals[abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm_set_vreg(vm, d_abs, v);
},
LocalSlot::Uninit | LocalSlot::OwnedArr(..) | LocalSlot::AliasArr(..) => {
vm_set_vreg(vm, d_abs, Val::uninit());
},
}
}

#[inline(never)]
pub(crate) fn vm_op_stl(vm: &mut Vm, abs: u64, a_abs: u64, flags: u8) -> bool {
match vm.local_slots[abs as usize] {
LocalSlot::Scalar | LocalSlot::Uninit => {},
LocalSlot::OwnedArr(..) | LocalSlot::AliasArr(..) => return vm_fail_msg_bool(vm, "attempt to use array in a scalar context"),
LocalSlot::UnresolvedArg(root) => if vm_local_root_is_arr(vm, root) {
return vm_fail_msg_bool(vm, "attempt to use array in a scalar context");
},
}
if vm.v_regs[a_abs as usize].is_rec_span() && !vm_op_pin_vreg(vm, a_abs) {
return false;
}
let v: Val = if (flags & 0x10) != 0 {
vm_take_vreg(vm, a_abs)
} else {
{ let src = vm.v_regs[a_abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm.local_slots[abs as usize] = LocalSlot::Scalar;
replace_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], v);
true
}

#[cold]
pub(crate) fn vm_op_ldspec(vm: &mut Vm, d: u64, a: u32, flags: u8, i_base: u64, v_base: u64) -> bool {
match 'try_1: {
let sv: SpecialVar = match SpecialVar::from_u8_tag(a as u8) {
Some(s) => s,
None => break 'try_1 Err(RuntimeError { msg: Str::lit("invalid special variable tag"), safe: false }),
};
if (flags & 0x10) != 0 {
vm.i_regs[(i_base + d) as usize] = match vm_get_special_i64(vm, sv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
} else {
let v: Val = match vm_get_special_val(vm, sv) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
vm_set_vreg(vm, v_base + d, v);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_stspec(vm: &mut Vm, d: u32, a_abs: u64) -> bool {
match 'try_2: {
let sv: SpecialVar = match SpecialVar::from_u8_tag(d as u8) {
Some(s) => s,
None => break 'try_2 Err(RuntimeError { msg: Str::lit("invalid special variable tag"), safe: false }),
};
match vm_pin_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
let v: Val = vm.v_regs[a_abs as usize];
match vm_set_special_val(vm, sv, v) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_stfld(vm: &mut Vm, d: u32, a_abs: u64, flags: u8, i_base: u64) -> bool {
match 'try_3: {
let k: u32 = if (flags & 1) != 0 {
d
} else {
match vm_check_field_idx(vm.i_regs[(i_base + d as u64) as usize]) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }
};
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
let v: Val = vm.v_regs[a_abs as usize];
match vm_set_field(vm, k, v) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_incfld(vm: &mut Vm, d_abs: u64, a: u32, flags: u8, i_base: u64) -> bool {
match 'try_4: {
let k: u32 = if (flags & 0x10) != 0 {
a
} else {
match vm_check_field_idx(vm.i_regs[(i_base + a as u64) as usize]) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }
};
let ik: IncrKind = match IncrKind::from_u8_tag(flags & 0x0f) {
Some(x) => x,
None => IncrKind::PreInc,
};
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
let cur: f64 = vm_field_to_num(vm, k);
let is_inc: bool = matches!(ik, IncrKind::PreInc) || matches!(ik, IncrKind::PostInc);
let is_post: bool = matches!(ik, IncrKind::PostInc) || matches!(ik, IncrKind::PostDec);
let next: f64 = if is_inc {
cur + 1.0
} else {
cur - 1.0
};
match vm_set_field(vm, k, Val::num(next)) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
vm.f_regs[d_abs as usize] = if is_post {
cur
} else {
next
};
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

pub(crate) fn vm_garr_ensure_fast(vm: &mut Vm, id: u64, kv: Val) -> u64 {
if kv.is_int() {
let iv: i64 = kv.as_i64();
if iv >= 1 && vm.globals_arr[id as usize].split_keys && (iv.wrapping_sub(1) as u64) < vm.globals_arr[id as usize].entry_count {
return iv.wrapping_sub(1) as u64;
}
let mut ibuf: [u8; 24] = [0u8; 24];
let st: u64 = fmt_i64_stack(iv, &mut ibuf);
return { let _ = &vm.globals_arr[id as usize]; let key = &ibuf[st as usize..24]; let sip = vm.sip_key; vm.globals_arr[id as usize].ensure_entry_h(key, 0, sip) };
}
if kv.has_str_id() {
let sid: StrId = kv.str_id();
if sid.is_const() {
return { let _ = &vm.globals_arr[id as usize]; let key = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid); let sip = vm.sip_key; vm.globals_arr[id as usize].ensure_entry_h(key, 0, sip) };
}
let pre_h: u64 = if vm.globals_arr[id as usize].split_keys {
0
} else {
{ let sip = vm.sip_key; let seed_tag = vm.sip_tag; vm.str_pool.hash_dyn(sid, sip, seed_tag) }
};
return { let _ = &vm.globals_arr[id as usize]; let key = vm.str_pool.dyn_slice(sid); let sip = vm.sip_key; vm.globals_arr[id as usize].ensure_entry_h(key, pre_h, sip) };
}
vm_arr_key_ensure(vm, 0, id, kv)
}

pub(crate) fn vm_garr_ld(vm: &mut Vm, d_abs: u64, id: u64, k_abs: u64, drop_k: bool) {
let kv: Val = vm.v_regs[k_abs as usize];
let eidx: u64 = vm_garr_ensure_fast(vm, id, kv);
let v: Val = { let src = vm.globals_arr[id as usize].read_entry_at(eidx); copy_slot(&mut vm.str_pool, src) };
vm_set_vreg_non_rec(vm, d_abs, v);
if drop_k && d_abs != k_abs && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
}

pub(crate) fn vm_garr_st(vm: &mut Vm, id: u64, k_abs: u64, copied: Val, drop_k: bool) {
let kv: Val = vm.v_regs[k_abs as usize];
let eidx: u64 = vm_garr_ensure_fast(vm, id, kv);
vm.globals_arr[id as usize].write_entry_at(&mut vm.str_pool, eidx, copied);
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
}

pub(crate) fn vm_garr_add(vm: &mut Vm, id: u64, k_abs: u64, delta: f64, drop_k: bool) {
let kv: Val = vm.v_regs[k_abs as usize];
if kv.is_int() && vm.globals_arr[id as usize].split_keys {
let iv: i64 = kv.as_i64();
if iv >= 1 && (iv.wrapping_sub(1) as u64) < vm.globals_arr[id as usize].entry_count {
let _ = vm.globals_arr[id as usize].add_num_at(&mut vm.str_pool, iv.wrapping_sub(1) as u64, delta, &vm.prog.str_blob, &vm.prog.str_spans);
return;
}
}
if kv.is_int() || kv.has_str_id() {
let eidx: u64 = vm_garr_ensure_fast(vm, id, kv);
let _ = vm.globals_arr[id as usize].add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
return;
}
if kv.is_rec_span() && kv.id > 0 && !vm.rec.is_owned {
let fk: u32 = kv.id;
let rbuf = &vm.reader.buf[..];
if !vm.rec.split_done && (vm.rec.fields.len() as u64) < fk as u64 {
{ let enc = vm.enc; vm.rec.ensure_field(fk, rbuf, &mut vm.re_cache, enc) };
}
let fidx: u64 = fk.wrapping_sub(1) as u64;
if fidx < vm.rec.fields.len() as u64 {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
let r0 = &rbuf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let sl: &[u8] = if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
};
let pre_h: u64 = if vm.rec.last_hash_val != 0 && vm.rec.last_hash_fk == fk {
vm.rec.last_hash_val
} else {
0
};
let new_h: u64 = { let sip = vm.sip_key; vm.globals_arr[id as usize].ensure_add_num_h(&mut vm.str_pool, sl, pre_h, sip, delta, &vm.prog.str_blob, &vm.prog.str_spans) };
if new_h != 0 {
vm.rec.last_hash_fk = fk;
vm.rec.last_hash_val = new_h;
}
return;
}
}
}
let eidx: u64 = vm_arr_key_ensure(vm, 0, id, kv);
let _ = vm.globals_arr[id as usize].add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
}

pub(crate) fn vm_garr_in(vm: &mut Vm, d_abs: u64, id: u64, k_abs: u64, drop_k: bool) {
let kv: Val = vm.v_regs[k_abs as usize];
let has: bool = vm_arr_key_contains(vm, 0, id, kv);
vm.i_regs[d_abs as usize] = if has {
1
} else {
0
};
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
}

pub(crate) fn vm_garr_del(vm: &mut Vm, id: u64, k_abs: u64, drop_k: bool) {
let kv: Val = vm.v_regs[k_abs as usize];
if let Some(v) = vm_arr_key_unlink(vm, 0, id, kv) {
let mut slot: Val = v;
drop_slot(&mut vm.str_pool, &mut slot);
if vm.globals_arr[id as usize].live_count == 0 && vm.globals_arr[id as usize].active_iters == 0 {
vm.globals_arr[id as usize].clear(&mut vm.str_pool);
}
}
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
}

#[inline(never)]
pub(crate) fn vm_op_arr_ld_slow(vm: &mut Vm, ak: u8, d_abs: u64, a: u32, kv: Val, slot_base: u64) -> bool {
match 'try_5: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, a, slot_base) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
let v: Val = if tag == 0 {
let eidx: u64 = vm_arr_key_ensure(vm, 0, id, kv);
{ let src = vm.globals_arr[id as usize].read_entry_at(eidx); copy_slot(&mut vm.str_pool, src) }
} else if tag == 1 {
let eidx: u64 = vm_arr_key_ensure(vm, 1, id, kv);
{ let src = vm.array_pool.arrays[id as usize].read_entry_at(eidx); copy_slot(&mut vm.str_pool, src) }
} else if tag == 2 {
let eidx: u64 = vm_arr_key_ensure(vm, 2, 0, kv);
{ let src = vm.argv_arr.read_entry_at(eidx); copy_slot(&mut vm.str_pool, src) }
} else {
let mut kb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, kv, &mut kb);
let rv: Val = vm_arr_get_vivify(vm, tag, id, &kb);
let _ = std::mem::replace(&mut vm.scratch_a, kb);
rv
};
vm_set_vreg(vm, d_abs, v);
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_arr_st_slow(vm: &mut Vm, ak: u8, d: u32, kv: Val, copied: Val, slot_base: u64) -> bool {
let r: Result<(), RuntimeError> = match 'try_6: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, d, slot_base) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
if tag == 0 {
let eidx: u64 = vm_arr_key_ensure(vm, 0, id, kv);
vm.globals_arr[id as usize].write_entry_at(&mut vm.str_pool, eidx, copied);
} else if tag == 1 {
let eidx: u64 = vm_arr_key_ensure(vm, 1, id, kv);
vm.array_pool.arrays[id as usize].write_entry_at(&mut vm.str_pool, eidx, copied);
} else if tag == 2 {
let eidx: u64 = vm_arr_key_ensure(vm, 2, 0, kv);
vm.argv_arr.write_entry_at(&mut vm.str_pool, eidx, copied);
} else {
let mut kb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, kv, &mut kb);
vm_arr_set(vm, tag, id, &kb, copied);
let _ = std::mem::replace(&mut vm.scratch_a, kb);
}
Ok(Ok(()))
} { Ok(v) => v, Err(e) => {
vm_clear_val_slot(&mut vm.str_pool, copied);
Err(e)
}, };
match r {
Ok(_) => true,
Err(e) => vm_set_err(vm, e),
}
}

#[inline(never)]
pub(crate) fn vm_op_arr_add_slow(vm: &mut Vm, ak: u8, d: u32, kv: Val, delta: f64, slot_base: u64) -> bool {
match 'try_7: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, d, slot_base) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
if tag == 0 {
let eidx: u64 = vm_arr_key_ensure(vm, 0, id, kv);
let _ = vm.globals_arr[id as usize].add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
} else if tag == 1 {
let eidx: u64 = vm_arr_key_ensure(vm, 1, id, kv);
let _ = vm.array_pool.arrays[id as usize].add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
} else if tag == 2 {
let eidx: u64 = vm_arr_key_ensure(vm, 2, 0, kv);
let _ = vm.argv_arr.add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
} else {
let mut kb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, kv, &mut kb);
vm_arr_add(vm, tag, id, &kb, delta);
let _ = std::mem::replace(&mut vm.scratch_a, kb);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_arr_in_slow(vm: &mut Vm, ak: u8, d_abs: u64, a: u32, kv: Val, slot_base: u64) -> bool {
match 'try_8: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, a, slot_base) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
let has: bool = if tag == 0 {
vm_arr_key_contains(vm, 0, id, kv)
} else if tag == 1 {
vm_arr_key_contains(vm, 1, id, kv)
} else if tag == 2 {
vm_arr_key_contains(vm, 2, 0, kv)
} else {
let mut kb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, kv, &mut kb);
let h: bool = vm_arr_contains(vm, tag, id, &kb);
let _ = std::mem::replace(&mut vm.scratch_a, kb);
h
};
vm.i_regs[d_abs as usize] = if has {
1
} else {
0
};
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_arr_del_slow(vm: &mut Vm, ak: u8, d: u32, kv: Val, slot_base: u64) -> bool {
match 'try_9: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, d, slot_base) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
if tag == 0 {
if let Some(v) = vm_arr_key_unlink(vm, 0, id, kv) {
let mut slot: Val = v;
drop_slot(&mut vm.str_pool, &mut slot);
if vm.globals_arr[id as usize].live_count == 0 && vm.globals_arr[id as usize].active_iters == 0 {
vm.globals_arr[id as usize].clear(&mut vm.str_pool);
}
}
} else if tag == 1 {
if let Some(v) = vm_arr_key_unlink(vm, 1, id, kv) {
let mut slot: Val = v;
drop_slot(&mut vm.str_pool, &mut slot);
if vm.array_pool.arrays[id as usize].live_count == 0 && vm.array_pool.arrays[id as usize].active_iters == 0 {
vm.array_pool.arrays[id as usize].clear(&mut vm.str_pool);
}
}
} else if tag == 2 {
if let Some(v) = vm_arr_key_unlink(vm, 2, 0, kv) {
let mut slot: Val = v;
drop_slot(&mut vm.str_pool, &mut slot);
if vm.argv_arr.live_count == 0 && vm.argv_arr.active_iters == 0 {
vm.argv_arr.clear(&mut vm.str_pool);
}
}
} else {
let mut kb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, kv, &mut kb);
vm_arr_delete(vm, tag, id, &kb);
let _ = std::mem::replace(&mut vm.scratch_a, kb);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_arr_del_all(vm: &mut Vm, ak: u8, d: u32, slot_base: u64) -> bool {
match 'try_10: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, d, slot_base) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
vm_arr_clear(vm, tag, id);
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_arr_len(vm: &mut Vm, ak: u8, flags: u8, d_abs: u64, a: u32, slot_base: u64) -> bool {
match 'try_11: {
let len: u64 = if (flags & 4) != 0 {
match vm_uncertain_len(vm, ak, a, slot_base) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }
} else {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, a, slot_base) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
vm_arr_len(vm, tag, id)
};
vm.i_regs[d_abs as usize] = len as i64;
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_forin_beg(vm: &mut Vm, ak: u8, a: u32, slot_base: u64) -> bool {
match 'try_12: {
let root: VarRoot = match vm_resolve_arr_root(vm, ak, a, slot_base) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
let (tag, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
if tag == 3 {
vm_ensure_environ_loaded(vm);
}
let (limit, clear_epoch) = if tag == 0 {
vm.globals_arr[id as usize].iter_begin()
} else if tag == 1 {
vm.array_pool.arrays[id as usize].iter_begin()
} else if tag == 2 {
vm.argv_arr.iter_begin()
} else {
vm.environ_arr.iter_begin()
};
vm.iters.push(ForInIter { arr: root, cursor: 0, limit, clear_epoch });
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_forin_next(vm: &mut Vm, d_abs: u64, a_abs: u64) -> bool {
match 'try_13: {
let top: u64 = vm.iters.len() as u64 - 1;
let it: ForInIter = vm.iters[top as usize];
let (tag, id) = match vm_root_to_storage(vm, it.arr) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
let mut cur: u64 = it.cursor;
let next_idx: Option<u64> = if tag == 0 {
vm.globals_arr[id as usize].iter_next_idx(&mut cur, it.limit, it.clear_epoch)
} else if tag == 1 {
vm.array_pool.arrays[id as usize].iter_next_idx(&mut cur, it.limit, it.clear_epoch)
} else if tag == 2 {
vm.argv_arr.iter_next_idx(&mut cur, it.limit, it.clear_epoch)
} else {
vm.environ_arr.iter_next_idx(&mut cur, it.limit, it.clear_epoch)
};
vm.iters[top as usize].cursor = cur;
match next_idx {
Some(eidx) => {
let kid: StrId = if tag == 0 {
vm.globals_arr[id as usize].set_last_idx(eidx);
match vm.globals_arr[id as usize].alloc_key_str(eidx, &mut vm.str_pool) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
} else if tag == 1 {
vm.array_pool.arrays[id as usize].set_last_idx(eidx);
match vm.array_pool.arrays[id as usize].alloc_key_str(eidx, &mut vm.str_pool) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
} else if tag == 2 {
vm.argv_arr.set_last_idx(eidx);
match vm.argv_arr.alloc_key_str(eidx, &mut vm.str_pool) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
} else {
vm.environ_arr.set_last_idx(eidx);
match vm.environ_arr.alloc_key_str(eidx, &mut vm.str_pool) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
vm_set_vreg(vm, a_abs, Val::str_val(kid));
vm.i_regs[d_abs as usize] = 1;
},
None => {
vm.i_regs[d_abs as usize] = 0;
},
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_match_const_slow(vm: &mut Vm, d_abs: u64, hv: Val, b: u64, neg: bool) {
let h: RegexHandle = vm.prog.regex_handles[b as usize];
let hit: bool = if let Some((lo, hi)) = vm_unmod_rec_range(vm, hv, true) {
vm.re_cache.is_match(h, &vm.reader.buf[lo as usize..hi as usize])
} else if hv.is_rec_span() && hv.id == 0 && hv.rec_gen() == vm.rec.gen_ && matches!(vm.rec.rec0_val, None) {
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
vm.re_cache.is_match(h, vm_rec0_slice(&vm.rec, &*vm.reader.buf))
} else if hv.has_str_id() {
let sid: StrId = hv.str_id();
if sid.is_const() {
vm.re_cache.is_match(h, const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid))
} else {
vm.re_cache.is_match(h, vm.str_pool.dyn_slice(sid))
}
} else {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, hv, &mut sa);
let r: bool = vm.re_cache.is_match(h, &sa);
let _ = std::mem::replace(&mut vm.scratch_a, sa);
r
};
vm.i_regs[d_abs as usize] = if hit != neg {
1
} else {
0
};
}

#[inline(never)]
pub(crate) fn vm_op_match_dyn(vm: &mut Vm, d_abs: u64, a_abs: u64, b_abs: u64, neg: bool) -> bool {
let mut sb: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
{ let v = vm.v_regs[b_abs as usize]; vm_val_to_bytes_into(vm, v, &mut sb) };
let hr: Result<RegexHandle, RuntimeError> = match 'try_14: {
Ok(Ok(match { let enc = vm.enc; let posix_mode = vm.posix_mode; vm.re_cache.get_or_compile(&sb, enc, posix_mode, false) } { Ok(v) => v, Err(e) => break 'try_14 Err(e) }))
} { Ok(v) => v, Err(e) => Err(vm_regex_err(&e)), };
let _ = std::mem::replace(&mut vm.scratch_b, sb);
let h: RegexHandle = match hr {
Ok(x) => x,
Err(e) => return vm_set_err(vm, e),
};
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[a_abs as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
let hit: bool = vm.re_cache.is_match(h, &sa);
let _ = std::mem::replace(&mut vm.scratch_a, sa);
vm.i_regs[d_abs as usize] = if hit != neg {
1
} else {
0
};
true
}

pub(crate) fn vm_sub_commit_rec0(vm: &mut Vm) -> bool {
match 'try_15: {
if vm.scratch_d.len() as u64 > MAX_STR_BYTES {
break 'try_15 Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
match vm_sync_fs_snap(vm) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
let old_fs: FsSnap = vm.rec.saved_fs;
vm.rec.reset(&mut vm.str_pool);
let new_rec: Bytes = std::mem::replace(&mut vm.scratch_d, Bytes::new());
let new_len: u64 = new_rec.len() as u64;
let old_rec: Bytes = std::mem::replace(rt::own_mut(&mut vm.rec.owned_rec), new_rec);
if (old_rec.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, old_rec);
}
vm_finish_owned_rec(vm, old_fs, new_len == 0, false);
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

pub(crate) fn vm_op_sub_op_slow(vm: &mut Vm, d_abs: u64, aux_off: u64, arr_kind: u8, flags: u8, i_base: u64, v_base: u64, slot_base: u64) -> bool {
match 'try_16: {
let mode: SubMode = if flags == 1 {
SubMode::Gsub
} else {
SubMode::Sub
};
vm.i_regs[d_abs as usize] = match vm_exec_sub_op(vm, mode, aux_off, arr_kind, i_base, v_base, slot_base) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SubFieldOutcome {
Done,
Failed,
Fallback,
}

impl Vm {
#[cold]
pub(crate) fn drop_scratch_d(&mut self) {
let _ = std::mem::replace(&mut self.scratch_d, Bytes::new());
}
}

impl Vm {
#[inline]
pub(crate) fn reset_scratch_d(&mut self) {
self.scratch_d.clear();
if self.scratch_d.capacity() as u64 > STR_POOL_MAX_REUSE_CAP {
self.drop_scratch_d();
}
}
}

impl Vm {
#[cold]
pub(crate) fn commit_sub_field_slow(&mut self, k: u32) -> bool {
let ok: bool = match 'try_17: {
let nid: StrId = match self.str_pool.alloc_bytes(&self.scratch_d) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
match commit_field_owned(self, k, Val::str_val(nid)) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(self, e), };
self.reset_scratch_d();
ok
}
}

impl Vm {
/// Zero-copy `sub`/`gsub` fast path for a constant regex and constant field `$k` (`k > 0`)
/// when the replacement is `Str`/`Strnum`/`Uninit` and `$k` is unmodified, absent, or a
/// modified `Str`/`Strnum`/`Uninit`.
pub(crate) fn sub_field(&mut self, d_abs: u64, h: RegexHandle, mode: SubMode, repl_v: Val, k: u32) -> SubFieldOutcome {
let fidx: u64 = k.wrapping_sub(1) as u64;
let rbuf = &self.reader.buf[..];
{ let enc = self.enc; self.rec.ensure_field(k, rbuf, &mut self.re_cache, enc) };
let consts = &self.prog.str_blob[..];
let spans = &self.prog.str_spans[..];
let in_bounds: bool = fidx < self.rec.fields.len() as u64;
let mut is_mod: bool = false;
let mut midx: u64 = 0;
let mut src_s: &[u8] = b"";
if in_bounds {
let fr: FieldRef = self.rec.fields[fidx as usize];
if fr.is_modified() {
is_mod = true;
midx = fr.mod_idx() as u64;
let mv: Val = self.rec.mod_fields[midx as usize];
if !mv.has_str_id() && !mv.is_uninit() {
return SubFieldOutcome::Fallback;
}
src_s = if mv.is_uninit() {
b""
} else {
val_str_slice(mv, &self.str_pool, consts, spans)
};
} else {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&self.rec, rbuf);
if lo < hi && hi <= r0.len() as u64 {
src_s = &r0[lo as usize..hi as usize];
}
}
}
let repl_s: &[u8] = if repl_v.is_uninit() {
b""
} else {
val_str_slice(repl_v, &self.str_pool, consts, spans)
};
let count: u64 = match ere_subst_into(&mut self.re_cache, h, mode, repl_s, src_s, &mut self.scratch_d, MAX_STR_BYTES) { Ok(v) => v, Err(e) => {
self.reset_scratch_d();
let _ = vm_set_err(self, e);
return SubFieldOutcome::Failed;
}, };
if count == 0 {
self.i_regs[d_abs as usize] = 0;
return SubFieldOutcome::Done;
}
let out_len: u64 = self.scratch_d.len() as u64;
if in_bounds && field_clobber_ready(self) && (self.ov_mask & 4) == 0 {
if out_len == 0 {
self.reset_scratch_d();
store_field_owned(self, fidx, Val::str_val(STR_EMPTY));
self.i_regs[d_abs as usize] = count as i64;
return SubFieldOutcome::Done;
}
if !str_buffer_is_oversized(self.scratch_d.capacity() as u64, out_len) {
if is_mod {
let mv: Val = self.rec.mod_fields[midx as usize];
if mv.has_str_id() && mv.str_id().is_dyn() {
let oid: StrId = mv.str_id();
let oidx: u64 = oid.index();
if self.str_pool.refs[oidx as usize] == 1 {
std::mem::swap(&mut self.str_pool.bufs[oidx as usize].bytes, &mut self.scratch_d);
self.reset_scratch_d();
self.str_pool.hashes[oidx as usize] = 0;
let _ = move_slot(&mut self.rec.mod_fields[midx as usize]);
store_field_owned(self, fidx, Val::str_val(oid));
self.i_regs[d_abs as usize] = count as i64;
return SubFieldOutcome::Done;
}
}
}
if let Some(nid) = self.str_pool.try_alloc_swap(&mut self.scratch_d) {
store_field_owned(self, fidx, Val::str_val(nid));
self.i_regs[d_abs as usize] = count as i64;
return SubFieldOutcome::Done;
}
}
}
if !self.commit_sub_field_slow(k) {
return SubFieldOutcome::Failed;
}
self.i_regs[d_abs as usize] = count as i64;
SubFieldOutcome::Done
}
}

#[inline(never)]
pub(crate) fn vm_op_sub_op(vm: &mut Vm, d_abs: u64, aux_off: u64, arr_kind: u8, flags: u8, i_base: u64, v_base: u64, slot_base: u64) -> bool {
if vm.prog.aux[aux_off as usize] == 0 && vm.prog.aux[(aux_off + 3) as usize] == VM_TGT_FLD_CONST {
let fk: u32 = vm.prog.aux[(aux_off + 4) as usize];
let repl_v: Val = vm.v_regs[(v_base + vm.prog.aux[(aux_off + 2) as usize] as u64) as usize];
if (repl_v.has_str_id() || repl_v.is_uninit()) && (fk > 0 || (!vm.rec.rec0_dirty && matches!(vm.rec.rec0_val, None))) {
let h: RegexHandle = vm.prog.regex_handles[vm.prog.aux[(aux_off + 1) as usize] as u64 as usize];
let mode: SubMode = if flags == 1 {
SubMode::Gsub
} else {
SubMode::Sub
};
if fk > 0 {
return match vm.sub_field(d_abs, h, mode, repl_v, fk) {
SubFieldOutcome::Done => true,
SubFieldOutcome::Failed => false,
SubFieldOutcome::Fallback => vm_op_sub_op_slow(vm, d_abs, aux_off, arr_kind, flags, i_base, v_base, slot_base),
};
}
let repl_s: &[u8] = if repl_v.is_uninit() {
b""
} else {
val_str_slice(repl_v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans)
};
if !vm.rec.is_owned && vm.live_rec_spans == 0 && vm.rec.fields.is_empty() && vm.rec.mod_fields.is_empty() && !vm.fs_dirty && (vm.ov_mask & 4) == 0 && vm_fs_snap_eq(vm.rec.saved_fs, vm.fs_snap) {
let src_s = &(&*vm.reader.buf)[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let count: u64 = match ere_subst_into(&mut vm.re_cache, h, mode, repl_s, src_s, rt::own_mut(&mut vm.rec.owned_rec), MAX_STR_BYTES) { Ok(v) => v, Err(e) => {
rt::own_mut(&mut vm.rec.owned_rec).clear();
return vm_set_err(vm, e);
}, };
if count == 0 {
vm.i_regs[d_abs as usize] = 0;
return true;
}
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
}
vm.rec.is_owned = true;
vm.rec.split_cursor = 0;
vm.rec.split_done = vm.rec.owned_rec.is_empty();
vm.rec.rec0_dirty = false;
vm.rec.rec0_strnum = false;
vm.rec.rec0_val = None;
vm.rec.last_hash_val = 0;
vm.rec.gen_ += 1;
vm.i_regs[d_abs as usize] = count as i64;
return true;
}
let src_s = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let count: u64 = match ere_subst_into(&mut vm.re_cache, h, mode, repl_s, src_s, &mut vm.scratch_d, MAX_STR_BYTES) { Ok(v) => v, Err(e) => {
vm.reset_scratch_d();
return vm_set_err(vm, e);
}, };
if count == 0 {
vm.i_regs[d_abs as usize] = 0;
return true;
}
vm.i_regs[d_abs as usize] = count as i64;
return vm_sub_commit_rec0(vm);
}
}
vm_op_sub_op_slow(vm, d_abs, aux_off, arr_kind, flags, i_base, v_base, slot_base)
}
