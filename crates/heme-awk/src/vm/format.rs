//! `apps/bawk2/vm/format.blood`.
use crate::*;

// ============================================================================
// String Concatenation, Comparisons, Formatting & Lvalue Helpers
// ============================================================================
pub(crate) fn vm_maybe_drop_next_store_alias(vm: &mut Vm, pc_after: u64, has_next: bool, next_ins: Instr, slot_base: u64, dst_rel: u32, lid: StrId) {
if !has_next || vm.str_pool.refs[lid.index() as usize] != 2 {
return;
}
let pc32: u32 = pc_after as u32;
if next_ins.op == Op::StG.bytecode_tag() && (next_ins.flags & 0x0f) == BANK_V {
let na: u32 = vm_rw(&vm.prog, pc32, 1, next_ins.a);
if na == dst_rel {
let ng: u64 = vm_rw(&vm.prog, pc32, 0, next_ins.dst) as u64;
if ng < vm.g_v.len() as u64 && vm.g_v[ng as usize].has_str_id() && vm.g_v[ng as usize].str_id() == lid {
drop_slot(&mut vm.str_pool, &mut vm.g_v[ng as usize]);
}
}
} else if next_ins.op == Op::StL.bytecode_tag() {
let na: u32 = vm_rw(&vm.prog, pc32, 1, next_ins.a);
if na == dst_rel {
let nl: u64 = vm_rw(&vm.prog, pc32, 0, next_ins.dst) as u64;
let labs: u64 = slot_base + nl;
if labs < vm.local_slots.len() as u64 && (matches!(vm.local_slots[labs as usize], LocalSlot::Scalar) || matches!(vm.local_slots[labs as usize], LocalSlot::Uninit)) && vm.local_vals[labs as usize].has_str_id() && vm.local_vals[labs as usize].str_id() == lid {
drop_slot(&mut vm.str_pool, &mut vm.local_vals[labs as usize]);
}
}
}
}

/// Resolves a `RecSpan` concat operand in place: ensures fields are split before any
/// borrowed slices are taken, and pins only modified fields (which have no record bytes).
pub(crate) fn vm_prepare_concat_recspan(vm: &mut Vm, abs: u64) -> Result<(), RuntimeError> {
let v: Val = vm.v_regs[abs as usize];
if !v.is_rec_span() {
return Ok(());
}
if v.rec_gen() != vm.rec.gen_ {
return Err(RuntimeError { msg: Str::lit("stale record span generation"), safe: false });
}
let fk: u32 = v.id;
if fk == 0 {
if matches!(vm.rec.rec0_val, Some(_)) {
vm_pin_vreg(vm, abs)?;
return Ok(());
}
vm_ensure_rec0_ready(vm);
return Ok(());
}
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
if vm_recspan_field_modified(v, &vm.rec) {
vm_pin_vreg(vm, abs)?;
};
Ok(())
}

pub(crate) fn vm_exec_concat(vm: &mut Vm, pc_after: u64, has_next: bool, next_ins: Instr, v_base: u64, slot_base: u64, dst_rel: u32, a_abs: u64, b_abs: u64, consume_lhs: bool) -> Result<(), RuntimeError> {
vm_prepare_concat_recspan(vm, a_abs)?;
if b_abs != a_abs {
vm_prepare_concat_recspan(vm, b_abs)?;
}
let dst_abs: u64 = v_base + dst_rel as u64;
if dst_abs != a_abs && dst_abs != b_abs {
vm_drop_vreg(vm, dst_abs);
}
let rhs_v: Val = vm.v_regs[b_abs as usize];
let lhs_v: Val = if consume_lhs {
vm_take_vreg(vm, a_abs)
} else {
vm.v_regs[a_abs as usize]
};
if consume_lhs && lhs_v.has_str_id() && lhs_v.str_id().is_dyn() {
vm_maybe_drop_next_store_alias(vm, pc_after, has_next, next_ins, slot_base, dst_rel, lhs_v.str_id());
}
let lhs_is_strlike: bool = lhs_v.has_str_id() || lhs_v.is_uninit() || lhs_v.is_rec_span();
let rhs_is_strlike: bool = rhs_v.has_str_id() || rhs_v.is_uninit() || rhs_v.is_rec_span();
let lhs_borrow: Option<&[u8]> = if lhs_v.is_rec_span() {
Some(vm_recspan_slice(lhs_v, &vm.rec, &*vm.reader.buf))
} else {
None
};
let rhs_borrow: Option<&[u8]> = if rhs_v.is_rec_span() {
Some(vm_recspan_slice(rhs_v, &vm.rec, &*vm.reader.buf))
} else {
None
};
let new_id: StrId = if lhs_is_strlike && rhs_is_strlike {
let lid: StrId = if lhs_v.has_str_id() {
lhs_v.str_id()
} else {
STR_EMPTY
};
let rid: StrId = if rhs_v.has_str_id() {
rhs_v.str_id()
} else {
STR_EMPTY
};
vm.str_pool.concat_ids(&vm.prog.str_blob, &vm.prog.str_spans, lhs_borrow, rhs_borrow, lid, rid, consume_lhs && !lhs_v.is_rec_span())?
} else {
let mut sa: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
let mut sb: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
sa.clear();
sb.clear();
if !lhs_is_strlike {
write_val_str_into(lhs_v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut sa, &vm.convfmt, vm.enc);
}
if !rhs_is_strlike {
write_val_str_into(rhs_v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut sb, &vm.convfmt, vm.enc);
}
let lid: StrId = if lhs_v.has_str_id() {
lhs_v.str_id()
} else {
STR_EMPTY
};
let rid: StrId = if rhs_v.has_str_id() {
rhs_v.str_id()
} else {
STR_EMPTY
};
let lb_opt: Option<&[u8]> = if lhs_is_strlike {
lhs_borrow
} else {
Some(&sa)
};
let rb_opt: Option<&[u8]> = if rhs_is_strlike {
rhs_borrow
} else {
Some(&sb)
};
let res: Result<StrId, RuntimeError> = match 'try_1: {
Ok(Ok(match vm.str_pool.concat_ids(&vm.prog.str_blob, &vm.prog.str_spans, lb_opt, rb_opt, lid, rid, consume_lhs && lhs_is_strlike && !lhs_v.is_rec_span()) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, sa);
let _ = std::mem::replace(&mut vm.scratch_b, sb);
match res {
Ok(id) => id,
Err(e) => return Err(e),
}
};
vm_set_vreg(vm, dst_abs, Val::str_val(new_id));
Ok(())
}

#[inline]
pub(crate) fn vm_cmp_field_bytes_vs_num(rel: RelOp, fb: f64, bytes: &[u8], can_strnum: bool, scratch: &mut Bytes, convfmt: &[u8], enc: Encoding) -> bool {
if can_strnum {
let np: NumParse = parse_awk_num_bytes(bytes);
if np.is_strnum {
return eval_float_rel(rel, np.val, fb);
}
}
if vm_is_exact_i53(fb) {
let mut ibuf: [u8; 24] = [0u8; 24];
let st: u64 = fmt_i64_stack(fb as i64, &mut ibuf);
return eval_rel_bytes(rel, bytes, &ibuf[st as usize..24]);
}
scratch.clear();
format_awk_num_into(scratch, fb, convfmt, enc);
eval_rel_bytes(rel, bytes, scratch)
}

pub(crate) fn vm_exec_cmp_field_num(vm: &mut Vm, rel: RelOp, k: u32, fb: f64) -> bool {
if k == 0 {
if let Some(rv) = vm.rec.rec0_val {
return { let b = Val::float(fb); let enc = vm.enc; eval_rel_vals_scratch(rel, rv, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) };
}
vm_ensure_rec0_ready(vm);
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
return { let can_strnum = vm.rec.rec0_strnum; let enc = vm.enc; vm_cmp_field_bytes_vs_num(rel, fb, r0, can_strnum, &mut vm.scratch_a, &vm.convfmt, enc) };
}
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (k - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return eval_float_rel(rel, 0.0, fb);
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
let mv: Val = vm.rec.mod_fields[fr.mod_idx() as u64 as usize];
return { let b = Val::float(fb); let enc = vm.enc; eval_rel_vals_scratch(rel, mv, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) };
}
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let sl: &[u8] = if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
};
{ let enc = vm.enc; vm_cmp_field_bytes_vs_num(rel, fb, sl, true, &mut vm.scratch_a, &vm.convfmt, enc) }
}

/// Converts a `Val` into a `FmtArg` without pinning unmodified `RecSpan`s.
/// `want_num`: `true` for numeric/star/char-strnum-aware conversions, `false` for `%s`.
/// `is_chr`: `true` for `%c`, where a `RecSpan` must check `Strnum` provenance (`"65"` -> `'A'`).
#[inline]
pub(crate) fn vm_val_to_fmt_arg(v: Val, rec: &RecordState, rec0: &[u8], want_num: bool, is_chr: bool) -> FmtArg {
if v.is_rec_span() {
let k: u32 = v.id;
if k == 0 {
if let Some(rv) = rec.rec0_val {
if rv.is_uninit() {
return FmtArg::Uninit;
}
if rv.is_int() {
return FmtArg::Int(rv.as_i64());
}
if rv.is_float() {
return FmtArg::Float(rv.as_f64());
}
}
if is_chr && rec.rec0_strnum {
let np: NumParse = parse_awk_num_bytes(rec0);
if np.is_strnum {
return FmtArg::Float(np.val);
}
}
return if !rec0.is_empty() {
FmtArg::RecSpan { lo: 0, hi: rec0.len() as u64 }
} else {
FmtArg::StrId(STR_EMPTY)
};
}
let fidx: u64 = (k - 1) as u64;
if fidx >= rec.fields.len() as u64 {
return FmtArg::StrId(STR_EMPTY);
}
let fr: FieldRef = rec.fields[fidx as usize];
if fr.is_modified() {
let mv: Val = rec.mod_fields[fr.mod_idx() as u64 as usize];
if mv.is_uninit() {
return FmtArg::Uninit;
}
if mv.is_int() {
return FmtArg::Int(mv.as_i64());
}
if mv.is_float() || (mv.is_strnum() && want_num) {
return FmtArg::Float(mv.as_f64());
}
return FmtArg::StrId(mv.str_id());
}
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
if lo < hi && hi <= rec0.len() as u64 {
if is_chr {
let np: NumParse = parse_awk_num_bytes(&rec0[lo as usize..hi as usize]);
if np.is_strnum {
return FmtArg::Float(np.val);
}
}
return FmtArg::RecSpan { lo, hi };
}
return FmtArg::StrId(STR_EMPTY);
}
if v.is_uninit() {
return FmtArg::Uninit;
}
if v.is_int() {
return FmtArg::Int(v.as_i64());
}
if v.is_float() || (v.is_strnum() && want_num) {
return FmtArg::Float(v.as_f64());
}
FmtArg::StrId(v.str_id())
}

pub(crate) fn vm_fill_fmt_args(plan: &FmtPlan, v_regs: &[Val], base: u64, argc: u64, rec: &RecordState, rec0: &[u8], out: &mut Vec<FmtArg>) {
out.clear();
let kinds = &plan.arg_kinds[..];
let n_fields: u64 = rec.fields.len() as u64;
let limit: u64 = if (kinds.len() as u64) < argc {
kinds.len() as u64
} else {
argc
};
for ai in 0..limit {
let ak: u8 = kinds[ai as usize];
let v: Val = v_regs[(base + ai) as usize];
if v.is_rec_span() && ak != 2 && v.id > 0 {
let fidx: u64 = (v.id - 1) as u64;
if fidx < n_fields {
let fr: FieldRef = rec.fields[fidx as usize];
if !fr.is_modified() {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
out.push(if lo < hi && hi <= rec0.len() as u64 {
FmtArg::RecSpan { lo, hi }
} else {
FmtArg::StrId(STR_EMPTY)
});
continue;
}
} else {
out.push(FmtArg::StrId(STR_EMPTY));
continue;
}
}
out.push(vm_val_to_fmt_arg(v, rec, rec0, ak != 1, ak == 2));
}
let mut ai: u64 = limit;
while ai < argc {
out.push(FmtArg::Uninit);
ai += 1;
}
}

pub(crate) fn vm_render_fmt_into(vm: &mut Vm, is_const_plan: bool, plan_or_vreg: u32, v_base: u64, arg_base_rel: u32, argc: u64, out: &mut Bytes) -> Result<(), RuntimeError> {
let base: u64 = v_base + arg_base_rel as u64;
let mut dyn_eidx: u64 = 0;
if !is_const_plan {
let mut fmt_b: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[(v_base + plan_or_vreg as u64) as usize]; vm_val_to_bytes_into(vm, v, &mut fmt_b) };
let fh_res: Result<FmtHandle, RuntimeError> = match 'try_4: {
Ok(Ok(match vm.fmt_cache.get_or_compile(&fmt_b) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, fmt_b);
match &fh_res {
Ok(fh) => {
dyn_eidx = fh.id as u64;
},
Err(e) => return Err(e.clone()),
}
}
if vm.live_rec_spans > 0 {
let mut need_rec0: bool = false;
let mut max_k: u32 = 0;
for k in 0..argc {
let v: Val = vm.v_regs[(base + k) as usize];
if v.is_rec_span() {
if v.rec_gen() != vm.rec.gen_ {
return Err(RuntimeError { msg: Str::lit("stale record span generation"), safe: false });
}
if v.id == 0 {
need_rec0 = true;
} else if v.id > max_k {
max_k = v.id;
}
}
}
if need_rec0 && vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
if max_k > 0 && !vm.rec.split_done && (vm.rec.fields.len() as u64) < max_k as u64 {
{ let enc = vm.enc; vm.rec.ensure_field(max_k, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
}
let rec0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if is_const_plan {
let pidx: u64 = plan_or_vreg as u64;
vm_fill_fmt_args(&vm.prog.fmt_plans[pidx as usize], &vm.v_regs, base, argc, &vm.rec, rec0, &mut vm.fmt_args);
{ let plan = &vm.prog.fmt_plans[pidx as usize]; let enc = vm.enc; fmt_render_with_rec(out, &mut vm.scratch_c, plan, &vm.fmt_args, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, rec0, &vm.convfmt, enc) }
} else {
vm_fill_fmt_args(&vm.fmt_cache.entries[dyn_eidx as usize].plan, &vm.v_regs, base, argc, &vm.rec, rec0, &mut vm.fmt_args);
{ let plan = &vm.fmt_cache.entries[dyn_eidx as usize].plan; let enc = vm.enc; fmt_render_with_rec(out, &mut vm.scratch_c, plan, &vm.fmt_args, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, rec0, &vm.convfmt, enc) }
}
}

pub(crate) fn vm_store_lvalue_owned(vm: &mut Vm, i_base: u64, v_base: u64, slot_base: u64, tgt_kind: u32, tgt_slot: u32, key_vreg: u32, arr_kind: u8, owned_val: Val) -> Result<(), RuntimeError> {
if tgt_kind == VM_TGT_GLOBAL_V {
replace_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], owned_val);
return Ok(());
}
if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = slot_base + tgt_slot as u64;
if { let slot = vm.local_slots[abs as usize]; vm_local_slot_is_arr(vm, slot) } {
vm_clear_val_slot(&mut vm.str_pool, owned_val);
return Err(RuntimeError { msg: Str::lit("attempt to use array in a scalar context"), safe: false });
}
vm.local_slots[abs as usize] = LocalSlot::Scalar;
replace_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], owned_val);
return Ok(());
}
if tgt_kind == VM_TGT_SPECIAL {
let res: Result<(), RuntimeError> = match SpecialVar::from_u8_tag(tgt_slot as u8) {
Some(sv) => match 'try_6: {
match vm_set_special_val(vm, sv, owned_val) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), },
None => Err(RuntimeError { msg: Str::lit("invalid special variable tag"), safe: false }),
};
vm_clear_val_slot(&mut vm.str_pool, owned_val);
match &res {
Ok(_) => return Ok(()),
Err(e) => return Err(e.clone()),
}
}
if tgt_kind == VM_TGT_FLD_CONST || tgt_kind == VM_TGT_FLD_IREG {
let k_res: Result<u32, RuntimeError> = if tgt_kind == VM_TGT_FLD_CONST {
Ok(tgt_slot)
} else {
match 'try_7: {
Ok(Ok(match vm_check_field_idx(vm.i_regs[(i_base + tgt_slot as u64) as usize]) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), }
};
let k: u32 = match k_res {
Ok(v) => v,
Err(e) => {
vm_clear_val_slot(&mut vm.str_pool, owned_val);
return Err(e);
},
};
let res: Result<(), RuntimeError> = match 'try_8: {
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
match vm_set_field(vm, k, owned_val) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
vm_clear_val_slot(&mut vm.str_pool, owned_val);
match &res {
Ok(_) => return Ok(()),
Err(e) => return Err(e.clone()),
}
}
let root_res: Result<(u8, u64), RuntimeError> = match 'try_9: {
let r: VarRoot = match vm_resolve_arr_root(vm, arr_kind, tgt_slot, slot_base) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(Ok(match vm_root_to_storage(vm, r) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let (tag, id) = match root_res {
Ok(p) => p,
Err(e) => {
vm_clear_val_slot(&mut vm.str_pool, owned_val);
return Err(e);
},
};
let mut kbuf: Bytes = std::mem::replace(&mut vm.scratch_c, Bytes::new());
{ let v = vm.v_regs[(v_base + key_vreg as u64) as usize]; vm_val_to_bytes_into(vm, v, &mut kbuf) };
vm_arr_set(vm, tag, id, &kbuf, owned_val);
let _ = std::mem::replace(&mut vm.scratch_c, kbuf);
Ok(())
}

pub(crate) fn vm_exec_sub_op(vm: &mut Vm, mode: SubMode, aux_off: u64, arr_kind: u8, i_base: u64, v_base: u64, slot_base: u64) -> Result<i64, RuntimeError> {
let pat_is_vreg: bool = vm.prog.aux[aux_off as usize] != 0;
let pat_slot: u32 = vm.prog.aux[(aux_off + 1) as usize];
let repl_vreg: u32 = vm.prog.aux[(aux_off + 2) as usize];
let tgt_kind: u32 = vm.prog.aux[(aux_off + 3) as usize];
let tgt_slot: u32 = vm.prog.aux[(aux_off + 4) as usize];
let key_vreg: u32 = vm.prog.aux[(aux_off + 5) as usize];
let h: RegexHandle = if !pat_is_vreg {
vm.prog.regex_handles[pat_slot as u64 as usize]
} else {
let mut pb: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
{ let v = vm.v_regs[(v_base + pat_slot as u64) as usize]; vm_val_to_bytes_into(vm, v, &mut pb) };
let hr: Result<RegexHandle, RuntimeError> = match 'try_10: {
Ok(Ok(match { let enc = vm.enc; let posix_mode = vm.posix_mode; vm.re_cache.get_or_compile(&pb, enc, posix_mode, false) } { Ok(v) => v, Err(e) => break 'try_10 Err(e) }))
} { Ok(v) => v, Err(e) => Err(vm_regex_err(&e)), };
let _ = std::mem::replace(&mut vm.scratch_b, pb);
match hr {
Ok(x) => x,
Err(e) => return Err(e),
}
};
if pat_is_vreg {
vm.re_cache.pin(h);
}
// Zero-copy fast path when replacement is `Str`/`Strnum`/`Uninit` and target is `$0` or a
// `Str`/`Strnum`/`Uninit` global/local (zero copies on miss; direct buffer swap on hit).
let repl_v: Val = vm.v_regs[(v_base + repl_vreg as u64) as usize];
if repl_v.has_str_id() || repl_v.is_uninit() {
let is_rec0_tgt: bool = (tgt_kind == VM_TGT_FLD_CONST && tgt_slot == 0) && matches!(vm.rec.rec0_val, None);
if is_rec0_tgt {
vm_ensure_rec0_ready(vm);
let repl_s: &[u8] = if repl_v.is_uninit() {
b""
} else {
let rid: StrId = repl_v.str_id();
if rid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, rid)
} else {
vm.str_pool.dyn_slice(rid)
}
};
let src_s = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let sr: Result<u64, RuntimeError> = match 'try_11: {
Ok(Ok(match ere_subst_into(&mut vm.re_cache, h, mode, repl_s, src_s, &mut vm.scratch_d, MAX_STR_BYTES) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if pat_is_vreg {
vm.re_cache.unpin(h);
}
let count: u64 = match sr {
Ok(c) => c,
Err(e) => {
vm.scratch_d.clear();
if vm.scratch_d.capacity() as u64 > STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, Bytes::new());
}
return Err(e);
},
};
if count == 0 {
return Ok(0);
}
vm.before_record_clobber(false)?;
vm_sync_fs_snap(vm)?;
let old_fs: FsSnap = vm.rec.saved_fs;
vm.rec.reset(&mut vm.str_pool);
let new_rec: Bytes = std::mem::replace(&mut vm.scratch_d, Bytes::new());
let new_len: u64 = new_rec.len() as u64;
let old_rec: Bytes = std::mem::replace(rt::own_mut(&mut vm.rec.owned_rec), new_rec);
if (old_rec.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, old_rec);
}
vm_finish_owned_rec(vm, old_fs, new_len == 0, false);
return Ok(count as i64);
}
if tgt_kind == VM_TGT_GLOBAL_V || tgt_kind == VM_TGT_LOCAL_V {
let labs: u64 = if tgt_kind == VM_TGT_LOCAL_V {
slot_base + tgt_slot as u64
} else {
0
};
let can_fast_var: bool = if tgt_kind == VM_TGT_GLOBAL_V {
let tv: Val = vm.g_v[tgt_slot as u64 as usize];
tv.has_str_id() || tv.is_uninit()
} else {
if { let slot = vm.local_slots[labs as usize]; vm_local_slot_is_arr(vm, slot) } {
false
} else {
let tv: Val = vm.local_vals[labs as usize];
tv.has_str_id() || tv.is_uninit()
}
};
if can_fast_var {
let tv: Val = if tgt_kind == VM_TGT_GLOBAL_V {
vm.g_v[tgt_slot as u64 as usize]
} else {
vm.local_vals[labs as usize]
};
if tgt_kind == VM_TGT_LOCAL_V {
vm.local_slots[labs as usize] = LocalSlot::Scalar;
}
let repl_s: &[u8] = if repl_v.is_uninit() {
b""
} else {
let rid: StrId = repl_v.str_id();
if rid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, rid)
} else {
vm.str_pool.dyn_slice(rid)
}
};
let src_s: &[u8] = if tv.is_uninit() {
b""
} else {
let sid: StrId = tv.str_id();
if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
}
};
let sr: Result<u64, RuntimeError> = match 'try_12: {
Ok(Ok(match ere_subst_into(&mut vm.re_cache, h, mode, repl_s, src_s, &mut vm.scratch_d, MAX_STR_BYTES) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if pat_is_vreg {
vm.re_cache.unpin(h);
}
let count: u64 = match sr {
Ok(c) => c,
Err(e) => {
vm.scratch_d.clear();
if vm.scratch_d.capacity() as u64 > STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, Bytes::new());
}
return Err(e);
},
};
if count == 0 {
return Ok(0);
}
let out_len: u64 = vm.scratch_d.len() as u64;
let mut swapped: bool = false;
let new_val: Val = if out_len > 0 && tv.has_str_id() && tv.str_id().is_dyn() {
let oid: StrId = tv.str_id();
let oidx: u64 = oid.index();
if vm.str_pool.refs[oidx as usize] == 1 {
let nb: Bytes = std::mem::replace(&mut vm.scratch_d, Bytes::new());
let ob: Bytes = std::mem::replace(&mut vm.str_pool.bufs[oidx as usize].bytes, nb);
if (ob.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, ob);
}
vm.str_pool.hashes[oidx as usize] = 0;
swapped = true;
Val::str_val(oid)
} else {
Val::str_val(vm.str_pool.alloc_bytes(&vm.scratch_d)?)
}
} else {
Val::str_val(vm.str_pool.alloc_bytes(&vm.scratch_d)?)
};
if swapped {
if tgt_kind == VM_TGT_GLOBAL_V {
vm.g_v[tgt_slot as u64 as usize] = new_val;
} else {
vm.local_vals[labs as usize] = new_val;
}
} else {
if tgt_kind == VM_TGT_GLOBAL_V {
replace_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], new_val);
} else {
replace_slot(&mut vm.str_pool, &mut vm.local_vals[labs as usize], new_val);
}
}
return Ok(count as i64);
}
}
}
let mut repl_b: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
{ let v = vm.v_regs[(v_base + repl_vreg as u64) as usize]; vm_val_to_bytes_into(vm, v, &mut repl_b) };
let mut src_b: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
src_b.clear();
let mut kbuf: Bytes = std::mem::replace(&mut vm.scratch_c, Bytes::new());
kbuf.clear();
let mut arr_tag: u8 = 0;
let mut arr_id: u64 = 0;
let mut fld_k: u32 = 0;
let load_res: Result<(), RuntimeError> = match 'try_13: {
if tgt_kind == VM_TGT_FLD_CONST || tgt_kind == VM_TGT_FLD_IREG {
fld_k = if tgt_kind == VM_TGT_FLD_CONST {
tgt_slot
} else {
match vm_check_field_idx(vm.i_regs[(i_base + tgt_slot as u64) as usize]) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
if fld_k == 0 {
if let Some(rv) = vm.rec.rec0_val {
write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut src_b, &vm.convfmt, vm.enc);
} else {
vm_ensure_rec0_ready(vm);
rt::push_bytes(&mut src_b, vm_rec0_slice(&vm.rec, &*vm.reader.buf));
}
} else {
let cf: Bytes = std::mem::replace(&mut vm.convfmt, Bytes::new());
vm_append_field_into(vm, fld_k, &cf, &mut src_b);
let _ = std::mem::replace(&mut vm.convfmt, cf);
}
} else if tgt_kind == VM_TGT_GLOBAL_V {
{ let v = vm.g_v[tgt_slot as u64 as usize]; vm_val_to_bytes_into(vm, v, &mut src_b) };
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = match vm_require_local_scalar(vm, slot_base, tgt_slot) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
{ let v = vm.local_vals[abs as usize]; vm_val_to_bytes_into(vm, v, &mut src_b) };
} else if tgt_kind == VM_TGT_SPECIAL {
let sv: SpecialVar = match SpecialVar::from_u8_tag(tgt_slot as u8) {
Some(s) => s,
None => break 'try_13 Err(RuntimeError { msg: Str::lit("invalid special variable tag"), safe: false }),
};
let sv_val: Val = match vm_get_special_val(vm, sv) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
vm_val_to_bytes_into(vm, sv_val, &mut src_b);
vm_clear_val_slot(&mut vm.str_pool, sv_val);
} else {
let root: VarRoot = match vm_resolve_arr_root(vm, arr_kind, tgt_slot, slot_base) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
let (t, id) = match vm_root_to_storage(vm, root) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
arr_tag = t;
arr_id = id;
{ let v = vm.v_regs[(v_base + key_vreg as u64) as usize]; vm_val_to_bytes_into(vm, v, &mut kbuf) };
let av: Val = vm_arr_get_vivify(vm, arr_tag, arr_id, &kbuf);
vm_val_to_bytes_into(vm, av, &mut src_b);
vm_clear_val_slot(&mut vm.str_pool, av);
}
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if let Err(e) = &load_res {
if pat_is_vreg {
vm.re_cache.unpin(h);
}
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
let _ = std::mem::replace(&mut vm.scratch_b, repl_b);
let _ = std::mem::replace(&mut vm.scratch_c, kbuf);
return Err(e.clone());
}
let mut out_b: Bytes = std::mem::replace(&mut vm.scratch_d, Bytes::new());
let sr: Result<u64, RuntimeError> = match 'try_14: {
Ok(Ok(match ere_subst_into(&mut vm.re_cache, h, mode, &repl_b, &src_b, &mut out_b, MAX_STR_BYTES) { Ok(v) => v, Err(e) => break 'try_14 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if pat_is_vreg {
vm.re_cache.unpin(h);
}
let count: u64 = match sr {
Ok(c) => c,
Err(e) => {
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
let _ = std::mem::replace(&mut vm.scratch_b, repl_b);
let _ = std::mem::replace(&mut vm.scratch_c, kbuf);
out_b.clear();
if (out_b.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
let _ = std::mem::replace(&mut vm.scratch_d, out_b);
}
return Err(e);
},
};
let store_res: Result<(), RuntimeError> = if count > 0 {
match 'try_15: {
let nid: StrId = match vm.str_pool.alloc_bytes(&out_b) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
let nval: Val = Val::str_val(nid);
if tgt_kind == VM_TGT_FLD_CONST || tgt_kind == VM_TGT_FLD_IREG {
match commit_field_owned(vm, fld_k, nval) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
} else if tgt_kind == VM_TGT_GLOBAL_V {
replace_slot(&mut vm.str_pool, &mut vm.g_v[tgt_slot as u64 as usize], nval);
} else if tgt_kind == VM_TGT_LOCAL_V {
let abs: u64 = slot_base + tgt_slot as u64;
vm.local_slots[abs as usize] = LocalSlot::Scalar;
replace_slot(&mut vm.str_pool, &mut vm.local_vals[abs as usize], nval);
} else if tgt_kind == VM_TGT_SPECIAL {
let sv: SpecialVar = match SpecialVar::from_u8_tag(tgt_slot as u8) {
Some(s) => s,
None => break 'try_15 Err(RuntimeError { msg: Str::lit("invalid special variable tag"), safe: false }),
};
let r: Result<(), RuntimeError> = match 'try_16: {
match vm_set_special_val(vm, sv, nval) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
vm_clear_val_slot(&mut vm.str_pool, nval);
if let Err(e) = &r {
break 'try_15 Err(e.clone());
}
} else {
vm_arr_set(vm, arr_tag, arr_id, &kbuf, nval);
}
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e), }
} else {
Ok(())
};
let _ = std::mem::replace(&mut vm.scratch_a, src_b);
let _ = std::mem::replace(&mut vm.scratch_b, repl_b);
let _ = std::mem::replace(&mut vm.scratch_c, kbuf);
let _ = std::mem::replace(&mut vm.scratch_d, out_b);
match &store_res {
Ok(_) => Ok(count as i64),
Err(e) => Err(e.clone()),
}
}
