//! `apps/bawk2/vm/builtins.blood`.
use crate::*;

/// Writes `data` (disjoint from `pool`) into `slot` as `Strnum` or `Str`, overwriting the slot's
/// existing dynamic `StrPool` buffer in place when `refs == 1` (invalidating its cached SipHash).
#[inline]
pub(crate) fn vm_store_strnum_bytes_into_slot(pool: &mut StrPool, slot: &mut Val, data: &[u8]) -> Result<(), RuntimeError> {
if data.is_empty() {
replace_slot(pool, slot, Val::str_val(STR_EMPTY));
return Ok(());
}
if slot.has_str_id() && slot.str_id().is_dyn() {
let nid: StrId = pool.replace_bytes(slot.str_id(), data)?;
let (is_sn, bits) = parse_strnum_bits(data);
*slot = if is_sn {
Val::strnum(nid, f64::from_bits(bits))
} else {
Val::str_val(nid)
};
return Ok(());
}
let val: Val = materialize_bytes(pool, data, true)?;
replace_slot(pool, slot, val);
Ok(())
}

/// Advances `NR` and `FNR` after a successful main-input read and clears their old overrides.
#[inline]
pub(crate) fn vm_advance_nr_fnr(vm: &mut Vm) {
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
if (vm.ov_mask & 3) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
vm.ov_mask = vm.ov_mask & 0xfc;
}
}

pub(crate) fn vm_exec_getline(vm: &mut Vm, mode: GetlineMode, aux_off: u64, i_base: u64, v_base: u64, slot_base: u64) -> Result<i64, RuntimeError> {
let tgt_kind: u32 = vm.prog.aux[aux_off as usize];
let tgt_slot: u32 = vm.prog.aux[(aux_off + 1) as usize];
let key_vreg: u32 = vm.prog.aux[(aux_off + 2) as usize];
let arr_kind: u8 = vm.prog.aux[(aux_off + 3) as usize] as u8;
let src_vreg: u32 = vm.prog.aux[(aux_off + 4) as usize];
match mode {
GetlineMode::Plain => {
vm.before_record_clobber(true)?;
let got: bool = vm_read_main_record(vm, false)?;
if got {
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
Ok(1)
} else {
Ok(0)
}
},
GetlineMode::IntoVar => {
if vm.rs.len() == 1 && !matches!(vm.reader.src, ReaderSource::Closed) {
if let Some((lo, hi)) = { let sep = vm.rs[0]; take_delimited_for(&mut vm.reader, sep, false) } {
vm_advance_nr_fnr(vm);
if tgt_kind == VM_TGT_GLOBAL_V {
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], &vm.reader.buf[lo as usize..hi as usize])?;
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = vm_require_local_scalar(vm, slot_base, tgt_slot)?;
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], &vm.reader.buf[lo as usize..hi as usize])?;
} else {
let val: Val = materialize_bytes(&mut vm.str_pool, &vm.reader.buf[lo as usize..hi as usize], true)?;
vm_store_lvalue_owned(vm, i_base, v_base, slot_base, tgt_kind, tgt_slot, key_vreg, arr_kind, val)?;
}
return Ok(1);
}
}
vm.before_record_clobber(true)?;
let got: bool = vm_read_main_record(vm, true)?;
if got {
vm_advance_nr_fnr(vm);
if tgt_kind == VM_TGT_GLOBAL_V {
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], &*vm.tmp_rec.owned_rec)?;
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = vm_require_local_scalar(vm, slot_base, tgt_slot)?;
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], &*vm.tmp_rec.owned_rec)?;
} else {
let val: Val = materialize_bytes(&mut vm.str_pool, &*vm.tmp_rec.owned_rec, true)?;
vm_store_lvalue_owned(vm, i_base, v_base, slot_base, tgt_kind, tgt_slot, key_vreg, arr_kind, val)?;
}
Ok(1)
} else {
Ok(0)
}
},
GetlineMode::FromFile | GetlineMode::IntoVarFile | GetlineMode::FromPipe | GetlineMode::IntoVarPipe => {
let is_pipe: bool = matches!(mode, GetlineMode::FromPipe) || matches!(mode, GetlineMode::IntoVarPipe);
let into_rec0: bool = matches!(mode, GetlineMode::FromFile) || matches!(mode, GetlineMode::FromPipe);
if vm.safe_mode {
let msg: &str = if is_pipe {
"pipe redirection is forbidden in safe mode"
} else {
"redirected getline is forbidden in safe mode"
};
return Err(RuntimeError { msg: rt::owned(&msg), safe: true });
}
let sv: Val = vm.v_regs[(v_base + src_vreg as u64) as usize];
let cached_idx: Option<u64> = if !is_pipe && sv.has_str_id() {
let sid: StrId = sv.str_id();
let ts = if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
};
vm.streams.find_cached_in_file(ts)
} else {
None
};
let idx: u64 = match cached_idx {
Some(ci) => ci,
None => {
let mut src_b: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, sv, &mut src_b);
let idx_res: Result<Option<u64>, RuntimeError> = match 'try_1: {
Ok(if is_pipe {
Ok(match vm.streams.ensure_in_pipe(&src_b, &*vm.reader.buf) { Ok(v) => v, Err(e) => break 'try_1 Err(e) })
} else {
Ok(match vm.streams.ensure_in_file(&src_b) { Ok(v) => v, Err(e) => break 'try_1 Err(e) })
})
} { Ok(v) => v, Err(e) => Err(e), };
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
match idx_res {
Ok(Some(x)) => x,
Ok(None) => return Ok(-1),
Err(RuntimeError { msg, safe }) => return Err(RuntimeError { msg: msg.clone(), safe }),
}
},
};
if into_rec0 {
vm.before_record_clobber(true)?;
vm_sync_fs_snap(vm)?;
let old_fs: FsSnap = vm.rec.saved_fs;
let got_res: Result<bool, RuntimeError> = match 'try_2: {
Ok(Ok(match { let fs_snap = vm.fs_snap; let enc = vm.enc; vm.streams.in_streams[idx as usize].reader.next_record(&mut vm.rec, &mut vm.str_pool, &vm.rs, fs_snap, &mut vm.re_cache, enc) } { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match &got_res {
Err(RuntimeError { msg, safe }) => {
if *safe || msg.contains("regular expression") || msg.contains("limit") {
return Err(RuntimeError { msg: rt::owned(&msg), safe: *safe });
}
Ok(-1)
},
Ok(false) => Ok(0),
Ok(true) => {
vm.rec.detach_rec0(&*vm.streams.in_streams[idx as usize].reader.buf);
vm_finish_rec_replace(vm, old_fs);
Ok(1)
},
}
} else {
if vm.rs.len() == 1 && !matches!(vm.streams.in_streams[idx as usize].reader.src, ReaderSource::Closed) {
if let Some((lo, hi)) = { let _ = &vm.streams.in_streams[idx as usize].reader; let sep = vm.rs[0]; take_delimited_for(&mut vm.streams.in_streams[idx as usize].reader, sep, false) } {
if tgt_kind == VM_TGT_GLOBAL_V {
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], &vm.streams.in_streams[idx as usize].reader.buf[lo as usize..hi as usize])?;
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = vm_require_local_scalar(vm, slot_base, tgt_slot)?;
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], &vm.streams.in_streams[idx as usize].reader.buf[lo as usize..hi as usize])?;
} else {
let val: Val = materialize_bytes(&mut vm.str_pool, &vm.streams.in_streams[idx as usize].reader.buf[lo as usize..hi as usize], true)?;
vm_store_lvalue_owned(vm, i_base, v_base, slot_base, tgt_kind, tgt_slot, key_vreg, arr_kind, val)?;
}
return Ok(1);
}
}
let got_res: Result<bool, RuntimeError> = match 'try_3: {
Ok(Ok(match { let enc = vm.enc; vm.streams.in_streams[idx as usize].reader.next_record(&mut vm.tmp_rec, &mut vm.str_pool, &vm.rs, FsSnap::DefaultSpace, &mut vm.re_cache, enc) } { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match &got_res {
Err(RuntimeError { msg, safe }) => {
if *safe || msg.contains("regular expression") || msg.contains("limit") {
return Err(RuntimeError { msg: rt::owned(&msg), safe: *safe });
}
Ok(-1)
},
Ok(false) => Ok(0),
Ok(true) => {
if tgt_kind == VM_TGT_GLOBAL_V {
let sl = vm_rec0_slice(&vm.tmp_rec, &*vm.streams.in_streams[idx as usize].reader.buf);
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], sl)?;
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = vm_require_local_scalar(vm, slot_base, tgt_slot)?;
let sl = vm_rec0_slice(&vm.tmp_rec, &*vm.streams.in_streams[idx as usize].reader.buf);
vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], sl)?;
} else {
let sl = vm_rec0_slice(&vm.tmp_rec, &*vm.streams.in_streams[idx as usize].reader.buf);
let val: Val = materialize_bytes(&mut vm.str_pool, sl, true)?;
vm_store_lvalue_owned(vm, i_base, v_base, slot_base, tgt_kind, tgt_slot, key_vreg, arr_kind, val)?;
}
Ok(1)
},
}
}
},
}
}

pub(crate) fn vm_split_fill_arr(arr: &mut AwkArray, pool: &mut StrPool, src: &[u8], fields: &[FieldRef], sip: SipKey) -> Result<(), RuntimeError> {
let count: u64 = fields.len() as u64;
if count == 0 {
if arr.entry_count > 0 || arr.used_slots > 0 {
arr.clear(pool);
}
arr.split_keys = true;
return Ok(());
}
let mut can_reuse: bool = arr.split_keys && arr.active_iters == 0 && arr.entry_count == arr.live_count;
if can_reuse && count < arr.entry_count {
if !arr.shrink_split_tail(pool, count, sip) {
can_reuse = false;
}
}
let reuse_n: u64 = if can_reuse {
if arr.entry_count < count {
arr.entry_count
} else {
count
}
} else {
arr.clear(pool);
0
};
for i in 0..reuse_n {
let fr: FieldRef = fields[i as usize];
let sl = if fr.is_modified() {
&src[..0]
} else {
&src[fr.lo as usize..fr.hi() as usize]
};
arr.reuse_split_entry(pool, i, sl)?;
}
if reuse_n < count {
let mut kbuf: [u8; 24] = [0u8; 24];
for i in reuse_n..count {
let st: u64 = fmt_i64_stack((i + 1) as i64, &mut kbuf);
let fr: FieldRef = fields[i as usize];
let sl = if fr.is_modified() {
&src[..0]
} else {
&src[fr.lo as usize..fr.hi() as usize]
};
let fval: Val = materialize_bytes(pool, sl, true)?;
arr.set(pool, &kbuf[st as usize..24], fval, sip);
}
}
arr.split_keys = true;
Ok(())
}

pub(crate) fn vm_split_on_tag(vm: &mut Vm, snap: FsSnap, sl: &[u8], tag: u8, id: u64) -> Result<u64, RuntimeError> {
if tag == 0 {
{ let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) }
} else if tag == 1 {
{ let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.array_pool.arrays[id as usize], &mut vm.str_pool, sip) }
} else {
{ let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.argv_arr, &mut vm.str_pool, sip) }
}
}

pub(crate) fn vm_split_on_arr(fields: &mut Vec<FieldRef>, snap: FsSnap, enc: Encoding, re_cache: &mut RegexCache, src: &[u8], arr: &mut AwkArray, pool: &mut StrPool, sip: SipKey) -> Result<u64, RuntimeError> {
split_slice_fields(src, snap, enc, fields, re_cache);
vm_split_fill_arr(arr, pool, src, fields, sip)?;
Ok(fields.len() as u64)
}

pub(crate) fn vm_exec_split(vm: &mut Vm, aux_off: u64, v_base: u64, slot_base: u64) -> Result<i64, RuntimeError> {
let base_rel: u32 = vm.prog.aux[aux_off as usize];
let n_scalar: u32 = vm.prog.aux[(aux_off + 1) as usize];
let arr_flags: u32 = vm.prog.aux[(aux_off + 2) as usize];
let arr_kind: u8 = (arr_flags & 3) as u8;
let sep_is_regex: bool = (arr_flags & 4) != 0;
let arr_slot: u32 = vm.prog.aux[(aux_off + 3) as usize];
let base: u64 = v_base + base_rel as u64;
let mut snap_owned: bool = false;
let snap: FsSnap = if n_scalar == 1 {
if !vm.rs.is_empty() {
if vm.fs_dirty {
vm_sync_fs_snap(vm)?;
}
vm.fs_snap
} else {
snap_owned = true;
{ let enc = vm.enc; let posix_mode = vm.posix_mode; vm_compile_fs_snap(&vm.fs, false, enc, posix_mode, &mut vm.re_cache) }?
}
} else {
let sep_v: Val = vm.v_regs[(base + 1) as usize];
if sep_v.has_str_id() {
let sid: StrId = sep_v.str_id();
let sep_sl = if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
};
if sep_sl.len() == 1 {
let b0: u8 = sep_sl[0];
if !sep_is_regex && b0 == b' ' {
FsSnap::DefaultSpace
} else if !(sep_is_regex && vm_is_ere_meta(b0)) {
FsSnap::SingleByte(b0)
} else {
snap_owned = true;
{ let enc = vm.enc; let posix_mode = vm.posix_mode; vm_compile_fs_snap_ex(sep_sl, false, true, enc, posix_mode, &mut vm.re_cache) }?
}
} else if sep_sl.is_empty() {
FsSnap::EmptyChars
} else {
snap_owned = true;
{ let enc = vm.enc; let posix_mode = vm.posix_mode; vm_compile_fs_snap_ex(sep_sl, false, sep_is_regex, enc, posix_mode, &mut vm.re_cache) }?
}
} else {
let mut sep_b: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
vm_val_to_bytes_into(vm, sep_v, &mut sep_b);
let r: Result<FsSnap, RuntimeError> = match 'try_6: {
Ok(Ok(match { let enc = vm.enc; let posix_mode = vm.posix_mode; vm_compile_fs_snap_ex(&sep_b, false, sep_is_regex, enc, posix_mode, &mut vm.re_cache) } { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_b, sep_b);
snap_owned = true;
match r {
Ok(s) => s,
Err(e) => return Err(e),
}
}
};
let (tag, id) = if arr_kind == VM_ARR_GLOBAL {
(0u8, arr_slot as u64)
} else {
let root_res: Result<(u8, u64), RuntimeError> = match 'try_7: {
let r: VarRoot = match vm_resolve_arr_root(vm, arr_kind, arr_slot, slot_base) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(Ok(match vm_root_to_storage(vm, r) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
match root_res {
Ok(p) => p,
Err(e) => {
if snap_owned {
vm_unpin_fs_snap(&mut vm.re_cache, snap);
}
return Err(e);
},
}
};
let src_v: Val = vm.v_regs[base as usize];
let count_res: Result<u64, RuntimeError> = if tag != 3 && src_v.is_rec_span() {
let fk: u32 = src_v.id;
let mut use_span: bool = false;
let mut slo: u64 = 0;
let mut shi: u64 = 0;
if fk == 0 {
if matches!(vm.rec.rec0_val, None) {
vm_ensure_rec0_ready(vm);
use_span = true;
shi = if vm.rec.is_owned {
vm.rec.owned_rec.len() as u64
} else {
vm.rec.borrow_hi - vm.rec.borrow_lo
};
}
} else {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (fk - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
use_span = true;
} else {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
use_span = true;
slo = fr.lo;
shi = fr.hi();
}
}
}
if use_span {
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let sl: &[u8] = if slo < shi && shi <= r0.len() as u64 {
&r0[slo as usize..shi as usize]
} else {
b""
};
match 'try_8: {
let c: u64 = if tag == 0 {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_8 Err(e) }
} else if tag == 1 {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.array_pool.arrays[id as usize], &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_8 Err(e) }
} else {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.argv_arr, &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_8 Err(e) }
};
Ok(Ok(c))
} { Ok(v) => v, Err(e) => Err(e), }
} else {
let mut src_b: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, src_v, &mut src_b);
let r: Result<u64, RuntimeError> = vm_split_on_tag(vm, snap, &src_b, tag, id);
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
r
}
} else if tag != 3 && src_v.has_str_id() {
let sid: StrId = src_v.str_id();
if sid.is_const() {
let sl = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid);
match 'try_9: {
let c: u64 = if tag == 0 {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
} else if tag == 1 {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.array_pool.arrays[id as usize], &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
} else {
match { let enc = vm.enc; let sip = vm.sip_key; vm_split_on_arr(&mut vm.split_rec.fields, snap, enc, &mut vm.re_cache, sl, &mut vm.argv_arr, &mut vm.str_pool, sip) } { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
Ok(Ok(c))
} { Ok(v) => v, Err(e) => Err(e), }
} else {
// Borrow dynamic string buffer via swap; `v_regs[base]` retains `sid` so any alias in `arr` has `refs >= 2`.
let lidx: u64 = sid.index();
let dyn_b: Bytes = std::mem::replace(&mut vm.str_pool.bufs[lidx as usize].bytes, Bytes::new());
let r: Result<u64, RuntimeError> = vm_split_on_tag(vm, snap, &dyn_b, tag, id);
let _ = std::mem::replace(&mut vm.str_pool.bufs[lidx as usize].bytes, dyn_b);
r
}
} else if tag != 3 && src_v.is_uninit() {
vm_split_on_tag(vm, snap, b"", tag, id)
} else {
let mut src_b: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, src_v, &mut src_b);
let r: Result<u64, RuntimeError> = if tag != 3 {
vm_split_on_tag(vm, snap, &src_b, tag, id)
} else {
vm_arr_clear(vm, tag, id);
{ let enc = vm.enc; split_slice_fields(&src_b, snap, enc, &mut vm.split_rec.fields, &mut vm.re_cache) };
let count: u64 = vm.split_rec.fields.len() as u64;
let mut kbuf: [u8; 24] = [0u8; 24];
match 'try_10: {
for i in 0..count {
let st: u64 = fmt_i64_stack((i + 1) as i64, &mut kbuf);
let fr: FieldRef = vm.split_rec.fields[i as usize];
let sl = if fr.is_modified() {
&src_b[..0]
} else {
&src_b[fr.lo as usize..fr.hi() as usize]
};
let fval: Val = match materialize_bytes(&mut vm.str_pool, sl, true) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
vm_arr_set(vm, tag, id, &kbuf[st as usize..24], fval);
}
vm.environ_arr.split_keys = true;
Ok(Ok(count))
} { Ok(v) => v, Err(e) => Err(e), }
};
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
r
};
if snap_owned {
vm_unpin_fs_snap(&mut vm.re_cache, snap);
}
match &count_res {
Ok(c) => Ok(*c as i64),
Err(e) => Err(e.clone()),
}
}

pub(crate) fn vm_exec_builtin(vm: &mut Vm, bf: BuiltinFn, a: u32, b: u32, v_base: u64, slot_base: u64) -> Result<Val, RuntimeError> {
let base: u64 = v_base + a as u64;
let argc: u64 = b as u64;
match bf {
BuiltinFn::Atan2 => {
let y: f64 = vm_vreg_to_num(vm, base)?;
let x: f64 = vm_vreg_to_num(vm, base + 1)?;
Ok(Val::num(rt::math::atan2(y, x)))
},
BuiltinFn::Cos => Ok(Val::num(rt::math::cos(vm_vreg_to_num(vm, base)?))),
BuiltinFn::Sin => Ok(Val::num(rt::math::sin(vm_vreg_to_num(vm, base)?))),
BuiltinFn::Exp => {
let x: f64 = vm_vreg_to_num(vm, base)?;
let r: f64 = rt::math::exp(x);
if x.is_finite() && !r.is_finite() && !r.is_nan() {
rt::sys::stdio::eprintln("hawk: warning: exp result out of range");
}
Ok(Val::num(r))
},
BuiltinFn::Log => {
let x: f64 = vm_vreg_to_num(vm, base)?;
if x <= 0.0 {
rt::sys::stdio::eprintln("hawk: warning: log argument out of domain");
}
Ok(Val::num(rt::math::ln(x)))
},
BuiltinFn::Sqrt => Ok(Val::num(vm_vreg_to_num(vm, base)?.sqrt())),
BuiltinFn::Int => {
let t: f64 = vm_vreg_to_num(vm, base)?.trunc();
Ok(Val::num(if t == 0.0 {
0.0
} else {
t
}))
},
BuiltinFn::Rand => Ok(Val::num(vm.rng.next_f64())),
BuiltinFn::Srand => {
let seed: i64 = if argc == 0 {
rt::sys::clock::wall().ns / 1_000_000_000
} else {
vm_f64_to_i64(vm_vreg_to_num(vm, base)?)
};
let prev: i64 = vm.rng.srand(seed);
if vm_i64_in_i53(prev) {
Ok(Val::int(prev))
} else {
Ok(Val::float(prev as f64))
}
},
BuiltinFn::Index => {
let va: Val = vm.v_regs[base as usize];
let vb: Val = vm.v_regs[(base + 1) as usize];
let pos: u64 = if va.has_str_id() && vb.has_str_id() {
let aid: StrId = va.str_id();
let bid: StrId = vb.str_id();
let hs = if aid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, aid)
} else {
vm.str_pool.dyn_slice(aid)
};
let ns = if bid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, bid)
} else {
vm.str_pool.dyn_slice(bid)
};
utf_index(hs, ns, vm.enc)
} else if va.is_rec_span() && va.id == 0 && va.rec_gen() == vm.rec.gen_ && !vm.rec.rec0_dirty && matches!(vm.rec.rec0_val, None) && vb.has_str_id() {
let bid: StrId = vb.str_id();
let ns = if bid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, bid)
} else {
vm.str_pool.dyn_slice(bid)
};
utf_index(vm_rec0_slice(&vm.rec, &*vm.reader.buf), ns, vm.enc)
} else {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
let mut sb: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
vm_val_to_bytes_into(vm, va, &mut sa);
vm_val_to_bytes_into(vm, vb, &mut sb);
let p: u64 = utf_index(&sa, &sb, vm.enc);
let _ = std::mem::replace(&mut vm.scratch_a, sa);
let _ = std::mem::replace(&mut vm.scratch_b, sb);
p
};
Ok(Val::int(pos as i64))
},
BuiltinFn::Length => {
let n: u64 = if argc == 0 {
if let Some(rv) = vm.rec.rec0_val {
vm_val_char_len(vm, rv)
} else {
vm_ensure_rec0_ready(vm);
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if matches!(vm.enc, Encoding::Single) {
r0.len() as u64
} else {
utf_char_len(r0, vm.enc)
}
}
} else {
let lv: Val = vm.v_regs[base as usize];
if matches!(vm.enc, Encoding::Single) && lv.has_str_id() {
vm.str_pool.len_of(&vm.prog.str_spans, lv.str_id())
} else if matches!(vm.enc, Encoding::Single) && lv.is_uninit() {
0
} else {
vm_val_char_len(vm, lv)
}
};
Ok(Val::int(n as i64))
},
BuiltinFn::Match => {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
let mut sb: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
{ let v = vm.v_regs[base as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
{ let v = vm.v_regs[(base + 1) as usize]; vm_val_to_bytes_into(vm, v, &mut sb) };
let hr: Result<RegexHandle, RuntimeError> = match 'try_12: {
Ok(Ok(match { let enc = vm.enc; let posix_mode = vm.posix_mode; vm.re_cache.get_or_compile(&sb, enc, posix_mode, false) } { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(e) => Err(vm_regex_err(&e)), };
let _ = std::mem::replace(&mut vm.scratch_b, sb);
let h: RegexHandle = match hr {
Ok(x) => x,
Err(e) => {
let _ = std::mem::replace(&mut vm.scratch_a, sa);
return Err(e);
},
};
let hay = &sa[..];
let hit: Option<MatchSpan> = vm.re_cache.find_from(h, hay, 0, 0);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.rstart_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.rlength_ov);
let ret: Val = match hit {
Some(sp) => {
let c0: u64 = byte_off_to_char_idx(hay, sp.lo, vm.enc);
let c1: u64 = byte_off_to_char_idx(hay, sp.hi, vm.enc);
vm.rstart = (c0 + 1) as f64;
vm.rlength = (c1 - c0) as f64;
Val::int((c0 + 1) as i64)
},
None => {
vm.rstart = 0.0;
vm.rlength = -1.0;
Val::int(0)
},
};
let _ = std::mem::replace(&mut vm.scratch_a, sa);
Ok(ret)
},
BuiltinFn::Split => Ok(Val::int(vm_exec_split(vm, a as u64, v_base, slot_base)?)),
BuiltinFn::Sprintf => {
if argc == 0 {
return Err(RuntimeError { msg: Str::lit("sprintf requires a format string"), safe: false });
}
let mut out: Bytes = std::mem::replace(&mut vm.scratch_d, Bytes::new());
out.clear();
let res: Result<StrId, RuntimeError> = match 'try_13: {
match vm_render_fmt_into(vm, false, a, v_base, a + 1, argc - 1, &mut out) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(Ok(match vm.str_pool.alloc_bytes(&out) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if (out.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, out);
}
match &res {
Ok(id) => Ok(Val::str_val(*id)),
Err(e) => Err(e.clone()),
}
},
BuiltinFn::Substr => {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[base as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
let st_pos_res: Result<i64, RuntimeError> = match 'try_14: {
Ok(Ok(vm_f64_to_i64(match vm_vreg_to_num(vm, base + 1) { Ok(v) => v, Err(e) => break 'try_14 Err(e) })))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let st_pos: i64 = match st_pos_res {
Ok(x) => x,
Err(e) => {
let _ = std::mem::replace(&mut vm.scratch_a, sa);
return Err(e);
},
};
let max_c: i64 = if argc == 3 {
let mc_res: Result<i64, RuntimeError> = match 'try_15: {
Ok(Ok(vm_f64_to_i64(match vm_vreg_to_num(vm, base + 2) { Ok(v) => v, Err(e) => break 'try_15 Err(e) })))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
match mc_res {
Ok(x) => x,
Err(e) => {
let _ = std::mem::replace(&mut vm.scratch_a, sa);
return Err(e);
},
}
} else {
i64::MAX
};
let (lo, hi) = utf_substr_range(&sa, st_pos, max_c, vm.enc);
let id_res: Result<StrId, RuntimeError> = match 'try_16: {
Ok(Ok(match vm.str_pool.alloc_bytes(&sa[lo as usize..hi as usize]) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, sa);
match &id_res {
Ok(id) => Ok(Val::str_val(*id)),
Err(e) => Err(e.clone()),
}
},
BuiltinFn::Tolower | BuiltinFn::Toupper => {
let target: LetterCase = if matches!(bf, BuiltinFn::Tolower) {
LetterCase::Lower
} else {
LetterCase::Upper
};
let va = vm.v_regs[base as usize];
let sid = if va.is_rec_span() && va.id == 0 && va.rec_gen() == vm.rec.gen_ && !vm.rec.rec0_dirty && matches!(vm.rec.rec0_val, None) {
{ let src = vm_rec0_slice(&vm.rec, &*vm.reader.buf); let enc = vm.enc; map_case_into(src, enc, target, &mut vm.scratch_a) };
vm.str_pool.alloc_bytes(&vm.scratch_a)?
} else if va.has_str_id() {
{ let src = val_str_slice(va, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans); let enc = vm.enc; map_case_into(src, enc, target, &mut vm.scratch_a) };
vm.str_pool.alloc_bytes(&vm.scratch_a)?
} else {
let mut sa = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, va, &mut sa);
{ let enc = vm.enc; map_case_into(&sa, enc, target, &mut vm.scratch_b) };
let _ = std::mem::replace(&mut vm.scratch_a, sa);
vm.str_pool.alloc_bytes(&vm.scratch_b)?
};
Ok(Val::str_val(sid))
},
BuiltinFn::System => {
if vm.safe_mode {
return Err(RuntimeError { msg: Str::lit("system() is forbidden in safe mode"), safe: true });
}
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[base as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
let rc_res: Result<i32, RuntimeError> = match 'try_17: {
Ok(Ok(match vm.streams.run_system(&sa, &*vm.reader.buf) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, sa);
match &rc_res {
Ok(rc) => Ok(Val::int(*rc as i64)),
Err(e) => Err(e.clone()),
}
},
BuiltinFn::Close => {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[base as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
let rc: i32 = vm.streams.close_named(&sa);
let _ = std::mem::replace(&mut vm.scratch_a, sa);
Ok(Val::int(rc as i64))
},
BuiltinFn::Fflush => {
let rc: i32 = if argc == 0 {
vm.streams.fflush_named(false, b"", &*vm.reader.buf)
} else {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[base as usize]; vm_val_to_bytes_into(vm, v, &mut sa) };
let r: i32 = vm.streams.fflush_named(true, &sa, &*vm.reader.buf);
let _ = std::mem::replace(&mut vm.scratch_a, sa);
r
};
Ok(Val::int(rc as i64))
},
BuiltinFn::Sub | BuiltinFn::Gsub => Err(RuntimeError { msg: Str::lit("unexpected sub/gsub in CallBuiltin"), safe: false }),
}
}

pub(crate) fn vm_uncertain_len(vm: &mut Vm, ak: u8, slot: u32, slot_base: u64) -> Result<u64, RuntimeError> {
if ak == VM_ARR_ARGV {
return Ok(vm.argv_arr.len());
}
if ak == VM_ARR_ENVIRON {
vm_ensure_environ_loaded(vm);
return Ok(vm.environ_arr.len());
}
if ak == VM_ARR_GLOBAL {
let g: u64 = slot as u64;
if g >= vm.g_v.len() as u64 {
return Ok(0);
}
let v: Val = vm.g_v[g as usize];
if v.is_uninit() {
return Ok(0);
}
return Ok(vm_val_char_len(vm, v));
}
let abs: u64 = slot_base + slot as u64;
match vm.local_slots[abs as usize] {
LocalSlot::Uninit => Ok(0),
LocalSlot::Scalar => Ok({ let v = vm.local_vals[abs as usize]; vm_val_char_len(vm, v) }),
LocalSlot::OwnedArr(id) => Ok(vm.array_pool.arrays[id as u64 as usize].len()),
LocalSlot::AliasArr(root) => {
let (tag, id) = vm_root_to_storage(vm, root)?;
Ok(vm_arr_len(vm, tag, id))
},
LocalSlot::UnresolvedArg(root) => match root {
VarRoot::BuiltinArgv => Ok(vm.argv_arr.len()),
VarRoot::BuiltinEnviron => {
vm_ensure_environ_loaded(vm);
Ok(vm.environ_arr.len())
},
VarRoot::Global(..) => {
let v: Val = vm.local_vals[abs as usize];
if v.is_uninit() {
Ok(0)
} else {
Ok(vm_val_char_len(vm, v))
}
},
VarRoot::Local(rabs) => {
let ru: u64 = rabs as u64;
match vm.local_slots[ru as usize] {
LocalSlot::OwnedArr(id) => Ok(vm.array_pool.arrays[id as u64 as usize].len()),
LocalSlot::AliasArr(r2) => {
let (tag, id) = vm_root_to_storage(vm, r2)?;
Ok(vm_arr_len(vm, tag, id))
},
_ => {
let v: Val = vm.local_vals[abs as usize];
if v.is_uninit() {
Ok(0)
} else {
Ok(vm_val_char_len(vm, v))
}
},
}
},
},
}
}
