//! `apps/bawk2/vm/eval.blood`.
use crate::*;

// ============================================================================
// General `NumLoopPlan` Executor (checked `i64` with exact deopt + `f64` mode)
// ============================================================================
#[inline]
pub(crate) fn vm_eval_float_rel_tag(tag: u8, a: f64, b: f64) -> bool {
if tag == 0 {
a == b
} else if tag == 1 {
a != b
} else if tag == 2 {
a < b
} else if tag == 3 {
a <= b
} else if tag == 4 {
a > b
} else {
a >= b
}
}

#[inline(never)]
pub(crate) fn vm_run_num_loop(plan: &NumLoopPlan, f_regs: &mut Vec<f64>, f_base: u64, exit_pc: u64) -> Result<Option<u64>, RuntimeError> {
if plan.n_i > VM_NUMLOOP_MAX_REGS || plan.n_f > VM_NUMLOOP_MAX_REGS {
return Ok(None);
}
let code = &plan.code[..];
let code_len: u64 = code.len() as u64;
let mut li: [i64; 32] = [0i64; 32];
let mut lf: [f64; 32] = [0.0; 32];
let is_int_mode: bool = plan.n_f == 0 && !plan.map_i.is_empty();
let mut use_map_i_wb: bool = false;
let mut f_start_lpc: u64 = 0;
if is_int_mode {
let mut all_i53: bool = true;
for k in 0..plan.map_i.len() as u64 {
let (lr, pf) = plan.map_i[k as usize];
let fv: f64 = f_regs[f_base.wrapping_add(pf as u64) as usize];
if !vm_is_exact_i53(fv) {
all_i53 = false;
break;
}
li[(lr as u64 & 31) as usize] = fv as i64;
}
if !all_i53 {
// Entry value is fractional, -0.0, NaN, or |x| > 2^53: stay inside fast f64 register loop.
for k in 0..plan.map_i.len() as u64 {
let (lr, pf) = plan.map_i[k as usize];
lf[(lr as u64 & 31) as usize] = f_regs[f_base.wrapping_add(pf as u64) as usize];
}
use_map_i_wb = true;
f_start_lpc = 0;
} else {
let i53_bias: i64 = I53_MAX;
let i53_span: u64 = I53_MAX.wrapping_mul(2) as u64;
let mut lpc: u64 = 0;
let mut tiered: bool = false;
while lpc < code_len {
let cur: u64 = lpc;
let ins: Instr = code[cur as usize];
lpc = cur.wrapping_add(1);
let op: u8 = ins.op;
if op == NumOp::CmpJmpI.bytecode_tag() {
let c: bool = vm_eval_int_rel_tag(ins.flags & 7, li[(ins.a as u64 & 31) as usize], li[(ins.b as u64 & 31) as usize]);
let take: bool = if (ins.flags & 8) != 0 {
!c
} else {
c
};
if take {
lpc = ins.dst as u64;
}
} else if op == NumOp::AddI.bytecode_tag() {
let s: i64 = li[(ins.a as u64 & 31) as usize].wrapping_add(li[(ins.b as u64 & 31) as usize]);
if s.wrapping_add(i53_bias) as u64 > i53_span {
tiered = true;
f_start_lpc = cur;
break;
}
li[(ins.dst as u64 & 31) as usize] = s;
} else if op == NumOp::SubI.bytecode_tag() {
let s: i64 = li[(ins.a as u64 & 31) as usize].wrapping_sub(li[(ins.b as u64 & 31) as usize]);
if s.wrapping_add(i53_bias) as u64 > i53_span {
tiered = true;
f_start_lpc = cur;
break;
}
li[(ins.dst as u64 & 31) as usize] = s;
} else if op == NumOp::MulI.bytecode_tag() {
let a: i64 = li[(ins.a as u64 & 31) as usize];
let b: i64 = li[(ins.b as u64 & 31) as usize];
let allow_nz: bool = (ins.flags & 1) != 0;
match vm_checked_i53_mul(a, b, allow_nz) {
Some(p) => {
li[(ins.dst as u64 & 31) as usize] = p;
},
None => {
tiered = true;
f_start_lpc = cur;
break;
},
}
} else if op == NumOp::MovI.bytecode_tag() {
li[(ins.dst as u64 & 31) as usize] = li[(ins.a as u64 & 31) as usize];
} else if op == NumOp::CmpI.bytecode_tag() {
li[(ins.dst as u64 & 31) as usize] = if vm_eval_int_rel_tag(ins.flags, li[(ins.a as u64 & 31) as usize], li[(ins.b as u64 & 31) as usize]) {
1
} else {
0
};
} else if op == NumOp::Jmp.bytecode_tag() {
lpc = decode_jump_target(ins.a, ins.b) as u64;
} else if op == NumOp::JmpTrue.bytecode_tag() {
if li[(ins.dst as u64 & 31) as usize] != 0 {
lpc = decode_jump_target(ins.a, ins.b) as u64;
}
} else if op == NumOp::JmpFalse.bytecode_tag() {
if li[(ins.dst as u64 & 31) as usize] == 0 {
lpc = decode_jump_target(ins.a, ins.b) as u64;
}
} else if op == NumOp::Exit.bytecode_tag() {
for k in 0..plan.map_i.len() as u64 {
let (lr, pf) = plan.map_i[k as usize];
f_regs[f_base.wrapping_add(pf as u64) as usize] = li[(lr as u64 & 31) as usize] as f64;
}
return Ok(Some(exit_pc));
} else {
return Ok(None);
}
}
if !tiered {
for k in 0..plan.map_i.len() as u64 {
let (lr, pf) = plan.map_i[k as usize];
f_regs[f_base.wrapping_add(pf as u64) as usize] = li[(lr as u64 & 31) as usize] as f64;
}
return Ok(Some(exit_pc));
}
// In-place `i64 -> f64` tier-down: promote all `li` registers to `lf` and resume at `f_start_lpc`.
for r in 0..plan.n_i as u64 {
lf[(r & 31) as usize] = li[(r & 31) as usize] as f64;
}
use_map_i_wb = true;
}
} else {
for k in 0..plan.map_f.len() as u64 {
let (lr, pf) = plan.map_f[k as usize];
lf[(lr as u64 & 31) as usize] = f_regs[f_base.wrapping_add(pf as u64) as usize];
}
}
let mut lpc: u64 = f_start_lpc;
while lpc < code_len {
let ins: Instr = code[lpc as usize];
lpc = lpc.wrapping_add(1);
let op: u8 = ins.op;
if op == NumOp::CmpJmpF.bytecode_tag() || op == NumOp::CmpJmpI.bytecode_tag() {
let c: bool = vm_eval_float_rel_tag(ins.flags & 7, lf[(ins.a as u64 & 31) as usize], lf[(ins.b as u64 & 31) as usize]);
let take: bool = if (ins.flags & 8) != 0 {
!c
} else {
c
};
if take {
lpc = ins.dst as u64;
}
} else if op == NumOp::AddF.bytecode_tag() || op == NumOp::AddI.bytecode_tag() {
lf[(ins.dst as u64 & 31) as usize] = lf[(ins.a as u64 & 31) as usize] + lf[(ins.b as u64 & 31) as usize];
} else if op == NumOp::SubF.bytecode_tag() || op == NumOp::SubI.bytecode_tag() {
lf[(ins.dst as u64 & 31) as usize] = lf[(ins.a as u64 & 31) as usize] - lf[(ins.b as u64 & 31) as usize];
} else if op == NumOp::MulF.bytecode_tag() || op == NumOp::MulI.bytecode_tag() {
lf[(ins.dst as u64 & 31) as usize] = lf[(ins.a as u64 & 31) as usize] * lf[(ins.b as u64 & 31) as usize];
} else if op == NumOp::MovF.bytecode_tag() || op == NumOp::MovI.bytecode_tag() {
lf[(ins.dst as u64 & 31) as usize] = lf[(ins.a as u64 & 31) as usize];
} else if op == NumOp::NegF.bytecode_tag() {
lf[(ins.dst as u64 & 31) as usize] = neg_f64(lf[(ins.a as u64 & 31) as usize]);
} else if op == NumOp::DivF.bytecode_tag() {
let fb: f64 = lf[(ins.b as u64 & 31) as usize];
if fb == 0.0 {
return Err(RuntimeError { msg: Str::lit("division by zero"), safe: false });
}
lf[(ins.dst as u64 & 31) as usize] = lf[(ins.a as u64 & 31) as usize] / fb;
} else if op == NumOp::ModF.bytecode_tag() {
let fb: f64 = lf[(ins.b as u64 & 31) as usize];
if fb == 0.0 {
return Err(RuntimeError { msg: Str::lit("division by zero attempted in %"), safe: false });
}
lf[(ins.dst as u64 & 31) as usize] = num_mod_nonzero(lf[(ins.a as u64 & 31) as usize], fb);
} else if op == NumOp::CmpF.bytecode_tag() || op == NumOp::CmpI.bytecode_tag() {
let c: bool = vm_eval_float_rel_tag(ins.flags, lf[(ins.a as u64 & 31) as usize], lf[(ins.b as u64 & 31) as usize]);
lf[(ins.dst as u64 & 31) as usize] = if c {
1.0
} else {
0.0
};
} else if op == NumOp::Jmp.bytecode_tag() {
lpc = decode_jump_target(ins.a, ins.b) as u64;
} else if op == NumOp::JmpTrue.bytecode_tag() {
if !(lf[(ins.dst as u64 & 31) as usize] == 0.0) {
lpc = decode_jump_target(ins.a, ins.b) as u64;
}
} else if op == NumOp::JmpFalse.bytecode_tag() {
if lf[(ins.dst as u64 & 31) as usize] == 0.0 {
lpc = decode_jump_target(ins.a, ins.b) as u64;
}
} else if op == NumOp::Exit.bytecode_tag() {
break;
} else {
return Ok(None);
}
}
if use_map_i_wb {
for k in 0..plan.map_i.len() as u64 {
let (lr, pf) = plan.map_i[k as usize];
f_regs[f_base.wrapping_add(pf as u64) as usize] = lf[(lr as u64 & 31) as usize];
}
} else {
for k in 0..plan.map_f.len() as u64 {
let (lr, pf) = plan.map_f[k as usize];
f_regs[f_base.wrapping_add(pf as u64) as usize] = lf[(lr as u64 & 31) as usize];
}
}
Ok(Some(exit_pc))
}

// ============================================================================
// Core 68-Op Iterative Bytecode Interpreter
// ============================================================================
#[inline(always)]
pub(crate) fn vm_fs_snap_eq(a: FsSnap, b: FsSnap) -> bool {
match a {
FsSnap::DefaultSpace => matches!(b, FsSnap::DefaultSpace),
FsSnap::SingleByte(sa) => match b {
FsSnap::SingleByte(sb) => sa == sb,
_ => false,
},
FsSnap::ParagraphByte(sa) => match b {
FsSnap::ParagraphByte(sb) => sa == sb,
_ => false,
},
FsSnap::EmptyChars => matches!(b, FsSnap::EmptyChars),
FsSnap::Regex(ha) => match b {
FsSnap::Regex(hb) => ha.id == hb.id && ha.gen_ == hb.gen_,
_ => false,
},
FsSnap::ParagraphRegex(ha) => match b {
FsSnap::ParagraphRegex(hb) => ha.id == hb.id && ha.gen_ == hb.gen_,
_ => false,
},
}
}

pub(crate) fn vm_set_err(vm: &mut Vm, e: RuntimeError) -> bool {
vm.pending_err = Some(e);
false
}

pub(crate) fn vm_fail_msg(vm: &mut Vm, msg: &str) -> VmStep {
vm.pending_err = Some(RuntimeError { msg: rt::owned(&msg), safe: false });
VmStep::Err
}

pub(crate) fn vm_fail_msg_bool(vm: &mut Vm, msg: &str) -> bool {
vm.pending_err = Some(RuntimeError { msg: rt::owned(&msg), safe: false });
false
}

pub(crate) fn vm_take_pending_err(vm: &mut Vm) -> RuntimeError {
match std::mem::replace(&mut vm.pending_err, None) {
Some(e) => e,
None => RuntimeError { msg: Str::lit("runtime error"), safe: false },
}
}

#[inline]
pub(crate) fn vm_unwind_if_needed(vm: &mut Vm) {
if !vm.frames.is_empty() || !vm.iters.is_empty() || !vm.local_slots.is_empty() {
vm_unwind_all(vm);
}
}

pub(crate) fn vm_drop_dyn_vreg_slow(vm: &mut Vm, abs: u64, sid: StrId) {
let idx: u64 = sid.index();
let rc: u32 = vm.str_pool.refs[idx as usize];
if rc > 1 && rc != u32::MAX {
vm.str_pool.refs[idx as usize] = rc - 1;
} else {
vm.str_pool.release(sid);
}
vm.v_regs[abs as usize] = Val::uninit();
}

#[inline]
pub(crate) fn vm_drop_dyn_vreg(vm: &mut Vm, abs: u64) {
let v: Val = vm.v_regs[abs as usize];
if v.has_str_id() && v.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, abs, v.str_id());
}
}

pub(crate) fn vm_stg_recspan_inplace(vm: &mut Vm, d: u64, a_abs: u64, av: Val, take_a: bool) -> bool {
let gv: Val = vm.g_v[d as usize];
if !gv.has_str_id() || !gv.str_id().is_dyn() || av.rec_gen() != vm.rec.gen_ {
return false;
}
let oid: StrId = gv.str_id();
let idx: u64 = oid.index();
if vm.str_pool.refs[idx as usize] != 1 {
return false;
}
let fk: u32 = av.id;
if fk == 0 {
if vm.rec.rec0_dirty || matches!(vm.rec.rec0_val, Some(_)) {
return false;
}
let sl = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if sl.is_empty() {
replace_slot(&mut vm.str_pool, &mut vm.g_v[d as usize], Val::str_val(STR_EMPTY));
if take_a {
let _ = vm_take_vreg(vm, a_abs);
}
return true;
}
let cap: u64 = vm.str_pool.bufs[idx as usize].bytes.capacity() as u64;
if cap < sl.len() as u64 || cap > STR_POOL_MAX_REUSE_CAP {
return false;
}
vm.str_pool.bufs[idx as usize].bytes.clear();
rt::push_bytes(&mut vm.str_pool.bufs[idx as usize].bytes, sl);
vm.str_pool.hashes[idx as usize] = 0;
if vm.rec.rec0_strnum {
let (sn, bits) = parse_strnum_bits(sl);
vm.g_v[d as usize] = if sn {
Val::strnum(oid, f64::from_bits(bits))
} else {
Val::str_val(oid)
};
} else if gv.is_strnum() {
vm.g_v[d as usize] = Val::str_val(oid);
}
if take_a {
let _ = vm_take_vreg(vm, a_abs);
}
return true;
}
let fidx: u64 = (fk - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return false;
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
return false;
}
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
if hi > r0.len() as u64 {
return false;
}
if lo >= hi {
replace_slot(&mut vm.str_pool, &mut vm.g_v[d as usize], Val::str_val(STR_EMPTY));
if take_a {
let _ = vm_take_vreg(vm, a_abs);
}
return true;
}
if !vm_store_strnum_inplace_fast(&mut vm.str_pool, &mut vm.g_v[d as usize], &r0[lo as usize..hi as usize]) {
return false;
}
if take_a {
let _ = vm_take_vreg(vm, a_abs);
}
true
}

#[inline(never)]
pub(crate) fn vm_op_pin_vreg(vm: &mut Vm, abs: u64) -> bool {
match 'try_11: {
match vm_pin_vreg_slow(vm, abs) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_pin_all_vregs(vm: &mut Vm) -> bool {
match 'try_12: {
match vm_pin_all_vregs(vm) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_vreg_to_num(vm: &mut Vm, abs: u64, out: &mut f64) -> bool {
match 'try_13: {
*out = match vm_vreg_to_num(vm, abs) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

pub(crate) fn vm_op_check_field_idx(vm: &mut Vm, raw: i64, out: &mut u32) -> bool {
match 'try_14: {
*out = match vm_check_field_idx(raw) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_v2i_bool(vm: &mut Vm, d_abs: u64, a_abs: u64) -> bool {
match 'try_15: {
match vm_pin_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
let b: bool = val_to_bool(vm.v_regs[a_abs as usize], &vm.str_pool, &vm.prog.str_spans);
vm.i_regs[d_abs as usize] = if b {
1
} else {
0
};
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_tostr(vm: &mut Vm, d_abs: u64, a_abs: u64, flags: u8) -> bool {
match 'try_16: {
let nv: Val = if flags == BANK_I {
vm.scratch_a.clear();
{ let x = vm.i_regs[a_abs as usize]; fmt_i64_into(&mut vm.scratch_a, x) };
Val::str_val(match vm.str_pool.alloc_bytes(&vm.scratch_a) { Ok(v) => v, Err(e) => break 'try_16 Err(e) })
} else if flags == BANK_F {
vm.scratch_a.clear();
{ let x = vm.f_regs[a_abs as usize]; let enc = vm.enc; format_awk_num_into(&mut vm.scratch_a, x, &vm.convfmt, enc) };
Val::str_val(match vm.str_pool.alloc_bytes(&vm.scratch_a) { Ok(v) => v, Err(e) => break 'try_16 Err(e) })
} else {
match vm_pin_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
let sv: Val = vm.v_regs[a_abs as usize];
if sv.is_uninit() {
Val::str_val(STR_EMPTY)
} else if sv.has_str_id() {
let sid: StrId = sv.str_id();
vm.str_pool.retain(sid);
Val::str_val(sid)
} else {
vm.scratch_a.clear();
{ let enc = vm.enc; write_val_str_into(sv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut vm.scratch_a, &vm.convfmt, enc) };
Val::str_val(match vm.str_pool.alloc_bytes(&vm.scratch_a) { Ok(v) => v, Err(e) => break 'try_16 Err(e) })
}
};
vm_set_vreg(vm, d_abs, nv);
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_divmod_f(vm: &mut Vm, d_abs: u64, a_abs: u64, b_abs: u64, flags: u8) -> bool {
let fa: f64 = vm.f_regs[a_abs as usize];
let fb: f64 = vm.f_regs[b_abs as usize];
if flags == 0 {
if fb == 0.0 {
return vm_fail_msg_bool(vm, "division by zero");
}
vm.f_regs[d_abs as usize] = fa / fb;
} else {
if fb == 0.0 {
return vm_fail_msg_bool(vm, "division by zero attempted in %");
}
vm.f_regs[d_abs as usize] = num_mod_nonzero(fa, fb);
}
true
}

/// Returns borrowed `(lo, hi)` in `vm.reader.buf` if `v` is a live unmodified borrowed `RecSpan`.
#[inline]
pub(crate) fn vm_unmod_rec_range(vm: &mut Vm, v: Val, allow_zero: bool) -> Option<(u64, u64)> {
if vm.rec.is_owned || !v.is_rec_span() || v.rec_gen() != vm.rec.gen_ {
return None;
}
let fk: u32 = v.id;
if fk == 0 {
return if allow_zero && !vm.rec.rec0_dirty {
Some((vm.rec.borrow_lo, vm.rec.borrow_hi))
} else {
None
};
}
if !vm.rec.split_done && (vm.rec.fields.len() as u64) < fk as u64 {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
let fidx: u64 = fk.wrapping_sub(1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return Some((0, 0));
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
return None;
}
let blo: u64 = vm.rec.borrow_lo;
if fr.lo < fr.hi() && fr.hi() <= vm.rec.borrow_hi.wrapping_sub(blo) {
Some((blo.wrapping_add(fr.lo), blo.wrapping_add(fr.hi())))
} else {
Some((0, 0))
}
}

#[inline(never)]
pub(crate) fn vm_op_concat_slow(vm: &mut Vm, pc_after: u64, has_next: bool, next_ins: Instr, v_base: u64, slot_base: u64, d: u32, a_abs: u64, b_abs: u64, consume_lhs: bool) -> bool {
let d_abs: u64 = v_base.wrapping_add(d as u64);
let lv: Val = vm.v_regs[a_abs as usize];
let rv: Val = vm.v_regs[b_abs as usize];
if consume_lhs && a_abs != b_abs && lv.has_str_id() && lv.str_id().is_dyn() {
let lid: StrId = lv.str_id();
let lidx: u64 = lid.index();
if vm.str_pool.refs[lidx as usize] == 1 {
let cur_len: u64 = vm.str_pool.bufs[lidx as usize].bytes.len() as u64;
let mut done: bool = false;
if cur_len <= MAX_STR_BYTES {
let rem: u64 = MAX_STR_BYTES.wrapping_sub(cur_len);
if rv.has_str_id() && rv.str_id().is_const() {
let rs = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, rv.str_id());
if (rs.len() as u64) <= rem {
if !rs.is_empty() {
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, rs);
vm.str_pool.hashes[lidx as usize] = 0;
}
done = true;
}
} else if rv.has_str_id() && rv.str_id().index() != lidx {
let ridx: u64 = rv.str_id().index();
let rlen: u64 = vm.str_pool.bufs[ridx as usize].bytes.len() as u64;
if rlen <= rem {
if rlen > 0 {
let rb: Bytes = std::mem::replace(&mut vm.str_pool.bufs[ridx as usize].bytes, Bytes::new());
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, &rb);
let _ = std::mem::replace(&mut vm.str_pool.bufs[ridx as usize].bytes, rb);
vm.str_pool.hashes[lidx as usize] = 0;
}
done = true;
}
} else if let Some((rlo, rhi)) = vm_unmod_rec_range(vm, rv, true) && rhi.wrapping_sub(rlo) <= rem {
if rhi > rlo {
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, &vm.reader.buf[rlo as usize..rhi as usize]);
vm.str_pool.hashes[lidx as usize] = 0;
}
done = true;
}
}
if done {
vm.v_regs[a_abs as usize] = Val::uninit();
if d_abs != a_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::str_val(lid));
} else {
vm.v_regs[d_abs as usize] = Val::str_val(lid);
}
return true;
}
}
} else if rv.has_str_id() && rv.str_id().is_const() && d_abs != a_abs && d_abs != b_abs && !vm.str_pool.free_ids.is_empty() {
if let Some((llo, lhi)) = vm_unmod_rec_range(vm, lv, false) {
let flen: u64 = lhi.wrapping_sub(llo);
let rs = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, rv.str_id());
if flen <= MAX_STR_BYTES && (rs.len() as u64) <= MAX_STR_BYTES.wrapping_sub(flen) && flen.wrapping_add(rs.len() as u64) > 0 {
let slot: u32 = vm.str_pool.free_ids.pop().ok_or(NotFound {}).unwrap_or(0);
let sidx: u64 = slot as u64;
vm.str_pool.bufs[sidx as usize].bytes.clear();
if flen > 0 {
rt::push_bytes(&mut vm.str_pool.bufs[sidx as usize].bytes, &vm.reader.buf[llo as usize..lhi as usize]);
}
if !rs.is_empty() {
rt::push_bytes(&mut vm.str_pool.bufs[sidx as usize].bytes, rs);
}
vm.str_pool.refs[sidx as usize] = 1;
vm.str_pool.hashes[sidx as usize] = 0;
if consume_lhs {
let _ = vm_take_vreg(vm, a_abs);
}
vm_set_vreg_non_rec(vm, d_abs, Val::str_val(StrId::from_dyn(slot)));
return true;
}
}
}
match 'try_17: {
match vm_exec_concat(vm, pc_after, has_next, next_ins, v_base, slot_base, d, a_abs, b_abs, consume_lhs) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

/// Pins a comparison operand, treating a past-NF `RecSpan` as `Uninit` (not empty `Str`).
pub(crate) fn vm_pin_cmp_vreg(vm: &mut Vm, abs: u64) -> Result<(), RuntimeError> {
let v: Val = vm.v_regs[abs as usize];
if v.is_rec_span() && v.rec_gen() == vm.rec.gen_ && v.id > 0 {
{ let enc = vm.enc; vm.rec.ensure_field(v.id, &*vm.reader.buf, &mut vm.re_cache, enc) };
if vm_recspan_absent(v, &vm.rec) {
vm.v_regs[abs as usize] = Val::uninit();
if vm.live_rec_spans > 0 {
vm.live_rec_spans -= 1;
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ (1u64 << abs));
}
return Ok(());
}
}
vm_pin_vreg(vm, abs)
}

#[inline(never)]
pub(crate) fn vm_op_cmpv_slow(vm: &mut Vm, flags: u8, d_abs: u64, a_abs: u64, b_abs: u64) -> bool {
let va0: Val = vm.v_regs[a_abs as usize];
let vb0: Val = vm.v_regs[b_abs as usize];
let rel_tag: u8 = flags & 0x3f;
let rel: RelOp = vm_rel_from_tag(rel_tag);
match 'try_18: {
let c: bool = if va0.is_rec_span() && vb0.is_str() && va0.rec_gen() == vm.rec.gen_ {
let fk: u32 = va0.id;
if fk == 0 {
if let Some(rv) = vm.rec.rec0_val {
{ let enc = vm.enc; eval_rel_vals_scratch(rel, rv, vb0, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
vm_ensure_rec0_ready(vm);
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let bid: StrId = vb0.str_id();
let bs = if bid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, bid)
} else {
vm.str_pool.dyn_slice(bid)
};
eval_rel_bytes(rel, r0, bs)
}
} else {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (fk - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
match vm_pin_cmp_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
if b_abs != a_abs {
match vm_pin_cmp_vreg(vm, b_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
}
{ let a = vm.v_regs[a_abs as usize]; let b = vm.v_regs[b_abs as usize]; let enc = vm.enc; eval_rel_vals_scratch(rel, a, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
let mv: Val = vm.rec.mod_fields[fr.mod_idx() as u64 as usize];
{ let enc = vm.enc; eval_rel_vals_scratch(rel, mv, vb0, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let fs: &[u8] = if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
};
let bid: StrId = vb0.str_id();
let bs = if bid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, bid)
} else {
vm.str_pool.dyn_slice(bid)
};
eval_rel_bytes(rel, fs, bs)
}
}
}
} else if vb0.is_rec_span() && va0.is_str() && vb0.rec_gen() == vm.rec.gen_ {
let fk: u32 = vb0.id;
if fk == 0 {
if let Some(rv) = vm.rec.rec0_val {
{ let enc = vm.enc; eval_rel_vals_scratch(rel, va0, rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
vm_ensure_rec0_ready(vm);
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let aid: StrId = va0.str_id();
let as_ = if aid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, aid)
} else {
vm.str_pool.dyn_slice(aid)
};
eval_rel_bytes(rel, as_, r0)
}
} else {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (fk - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
match vm_pin_cmp_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
if b_abs != a_abs {
match vm_pin_cmp_vreg(vm, b_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
}
{ let a = vm.v_regs[a_abs as usize]; let b = vm.v_regs[b_abs as usize]; let enc = vm.enc; eval_rel_vals_scratch(rel, a, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
let mv: Val = vm.rec.mod_fields[fr.mod_idx() as u64 as usize];
{ let enc = vm.enc; eval_rel_vals_scratch(rel, va0, mv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let fs: &[u8] = if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
};
let aid: StrId = va0.str_id();
let as_ = if aid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, aid)
} else {
vm.str_pool.dyn_slice(aid)
};
eval_rel_bytes(rel, as_, fs)
}
}
}
} else if va0.is_rec_span() && vb0.is_rec_span() && va0.rec_gen() == vm.rec.gen_ && vb0.rec_gen() == vm.rec.gen_ {
let ka: u32 = va0.id;
let kb: u32 = vb0.id;
if ka == 0 || kb == 0 {
vm_ensure_rec0_ready(vm);
}
if ka > 0 {
{ let enc = vm.enc; vm.rec.ensure_field(ka, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
if kb > 0 && kb != ka {
{ let enc = vm.enc; vm.rec.ensure_field(kb, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
let a_absent: bool = vm_recspan_absent(va0, &vm.rec);
let b_absent: bool = vm_recspan_absent(vb0, &vm.rec);
let a_mod: bool = vm_recspan_field_modified(va0, &vm.rec);
let b_mod: bool = vm_recspan_field_modified(vb0, &vm.rec);
if a_absent || b_absent || a_mod || b_mod {
match vm_pin_cmp_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
if b_abs != a_abs {
match vm_pin_cmp_vreg(vm, b_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
}
{ let a = vm.v_regs[a_abs as usize]; let b = vm.v_regs[b_abs as usize]; let enc = vm.enc; eval_rel_vals_scratch(rel, a, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
} else {
let rbuf = &vm.reader.buf[..];
let asl = vm_recspan_slice(va0, &vm.rec, rbuf);
let bsl = vm_recspan_slice(vb0, &vm.rec, rbuf);
let a_sn: bool = vm_recspan_strnum_eligible(va0, &vm.rec);
let b_sn: bool = vm_recspan_strnum_eligible(vb0, &vm.rec);
if a_sn && b_sn {
let anp: NumParse = parse_awk_num_bytes(asl);
let bnp: NumParse = parse_awk_num_bytes(bsl);
if anp.is_strnum && bnp.is_strnum {
eval_float_rel(rel, anp.val, bnp.val)
} else {
eval_rel_bytes(rel, asl, bsl)
}
} else {
eval_rel_bytes(rel, asl, bsl)
}
}
} else {
match vm_pin_cmp_vreg(vm, a_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
if b_abs != a_abs {
match vm_pin_cmp_vreg(vm, b_abs) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
}
{ let a = vm.v_regs[a_abs as usize]; let b = vm.v_regs[b_abs as usize]; let enc = vm.enc; eval_rel_vals_scratch(rel, a, b, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &vm.convfmt, enc, &mut vm.scratch_a) }
};
vm.i_regs[d_abs as usize] = if c {
1
} else {
0
};
if (flags & 0x40) != 0 {
vm_drop_dyn_vreg(vm, a_abs);
}
if (flags & 0x80) != 0 {
vm_drop_dyn_vreg(vm, b_abs);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

pub(crate) fn vm_op_enter_num_loop(vm: &mut Vm, pidx: u64, f_base: u64, exit_pc: u64, pc: &mut u64) -> bool {
match 'try_19: {
if let Some(next_pc) = match vm_run_num_loop(&vm.prog.num_loops[pidx as usize], &mut vm.f_regs, f_base, exit_pc) { Ok(v) => v, Err(e) => break 'try_19 Err(e) } {
*pc = next_pc;
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline]
pub(crate) fn vm_check_call_u32(len: u64, add: u64) -> Result<(), RuntimeError> {
let max: u64 = u32::MAX as u64;
if add > max || len > max - add {
return Err(RuntimeError { msg: Str::lit("function call nesting too deep"), safe: false });
};
Ok(())
}

#[inline(never)]
pub(crate) fn vm_op_call_fn(vm: &mut Vm, fn_id: u32, cs_id: u32, pc: &mut u64, end: &mut u64, i_base: &mut u64, f_base: &mut u64, v_base: &mut u64, slot_base: &mut u64) -> bool {
match 'try_20: {
if vm.frames.len() as u64 >= VM_MAX_CALL_DEPTH {
break 'try_20 Err(RuntimeError { msg: Str::lit("function call nesting too deep"), safe: false });
}
let fm_entry: u32 = vm.prog.funcs[fn_id as u64 as usize].entry_pc;
let fm_end: u32 = vm.prog.funcs[fn_id as u64 as usize].end_pc;
let fm_ni: u64 = vm.prog.funcs[fn_id as u64 as usize].n_i as u64;
let fm_nf: u64 = vm.prog.funcs[fn_id as u64 as usize].n_f as u64;
let fm_nv: u64 = vm.prog.funcs[fn_id as u64 as usize].n_v as u64;
let fm_np: u64 = vm.prog.funcs[fn_id as u64 as usize].n_params as u64;
let fm_nl: u64 = vm.prog.funcs[fn_id as u64 as usize].n_local_slots as u64;
let new_ib: u64 = vm.i_regs.len() as u64;
let new_fb: u64 = vm.f_regs.len() as u64;
let new_vb: u64 = vm.v_regs.len() as u64;
let new_sb: u64 = vm.local_slots.len() as u64;
match vm_check_call_u32(new_ib, fm_ni) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
match vm_check_call_u32(new_fb, fm_nf) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
match vm_check_call_u32(new_vb, fm_nv) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
match vm_check_call_u32(new_sb, fm_nl) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
match vm_check_call_u32(vm.iters.len() as u64, 0) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
if vm.prog.funcs[fn_id as u64 as usize].effects.has(EFF_MAY_CLOBBER_REC) {
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
}
let cs: CallSite = vm.prog.call_sites[cs_id as u64 as usize];
let new_itb: u32 = vm.iters.len() as u64 as u32;
for _ in 0..fm_ni {
vm.i_regs.push(0);
}
for _ in 0..fm_nf {
vm.f_regs.push(0.0);
}
for _ in 0..fm_nv {
vm.v_regs.push(Val::uninit());
}
for _ in 0..fm_nl {
vm.local_slots.push(LocalSlot::Uninit);
vm.local_vals.push(Val::uninit());
}
let bind_n: u64 = if (cs.argc as u64) < fm_np {
cs.argc as u64
} else {
fm_np
};
for p in 0..bind_n {
let ca: CallArgDesc = vm.prog.call_args[(cs.aux_off as u64 + p) as usize];
let abs: u64 = new_sb + p;
if ca.arg_kind == ARG_KIND_IREG {
vm.local_slots[abs as usize] = LocalSlot::Scalar;
let iv: i64 = vm.i_regs[(*i_base + ca.slot as u64) as usize];
vm.local_vals[abs as usize] = if vm_i64_in_i53(iv) {
Val::int(iv)
} else {
Val::float(iv as f64)
};
} else if ca.arg_kind == ARG_KIND_FREG {
vm.local_slots[abs as usize] = LocalSlot::Scalar;
vm.local_vals[abs as usize] = Val::num(vm.f_regs[(*f_base + ca.slot as u64) as usize]);
} else if ca.arg_kind == ARG_KIND_VREG {
let sabs: u64 = *v_base + ca.slot as u64;
match vm_pin_vreg(vm, sabs) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
vm.local_slots[abs as usize] = LocalSlot::Scalar;
vm.local_vals[abs as usize] = { let src = vm.v_regs[sabs as usize]; copy_slot(&mut vm.str_pool, src) };
} else if ca.arg_kind == ARG_KIND_GLOBAL {
if ca.bank_or_root_tag == 1 {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(VarRoot::Global(ca.slot));
} else {
vm.local_slots[abs as usize] = LocalSlot::UnresolvedArg(VarRoot::Global(ca.slot));
vm.local_vals[abs as usize] = { let src = vm.g_v[ca.slot as u64 as usize]; copy_slot(&mut vm.str_pool, src) };
}
} else if ca.arg_kind == ARG_KIND_LOCAL {
let cabs: u64 = *slot_base + ca.slot as u64;
match vm.local_slots[cabs as usize] {
LocalSlot::AliasArr(root) => {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(root);
},
LocalSlot::OwnedArr(..) => {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(VarRoot::Local(cabs as u32));
},
LocalSlot::Scalar => {
vm.local_slots[abs as usize] = LocalSlot::Scalar;
if ca.bank_or_root_tag != 0 {
let snap_reg: u64 = if ca.bank_or_root_tag == 1 {
ca.aux as u64
} else {
vm.prog.call_args[(cs.aux_off as u64 + cs.argc as u64 + ca.aux as u64) as usize].slot as u64
};
let sabs: u64 = *v_base + snap_reg;
match vm_pin_vreg(vm, sabs) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
vm.local_vals[abs as usize] = { let src = vm.v_regs[sabs as usize]; copy_slot(&mut vm.str_pool, src) };
} else {
vm.local_vals[abs as usize] = { let src = vm.local_vals[cabs as usize]; copy_slot(&mut vm.str_pool, src) };
}
},
LocalSlot::Uninit => {
vm.local_slots[abs as usize] = LocalSlot::UnresolvedArg(VarRoot::Local(cabs as u32));
},
LocalSlot::UnresolvedArg(root) => {
vm.local_slots[abs as usize] = LocalSlot::UnresolvedArg(root);
vm.local_vals[abs as usize] = { let src = vm.local_vals[cabs as usize]; copy_slot(&mut vm.str_pool, src) };
},
}
} else if ca.arg_kind == ARG_KIND_ARGV {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(VarRoot::BuiltinArgv);
} else if ca.arg_kind == ARG_KIND_ENVIRON {
vm.local_slots[abs as usize] = LocalSlot::AliasArr(VarRoot::BuiltinEnviron);
}
}
vm.frames.push(CallFrame { func_id: fn_id, ret_pc: *pc as u32, ret_bank: cs.ret_bank, ret_reg: cs.ret_reg, i_base: *i_base as u32, f_base: *f_base as u32, v_base: *v_base as u32, slot_base: *slot_base as u32, iter_base: new_itb });
*i_base = new_ib;
*f_base = new_fb;
*v_base = new_vb;
*slot_base = new_sb;
*pc = fm_entry as u64;
*end = fm_end as u64;
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_ret(vm: &mut Vm, a: u64, flags: u8, root_end: u32, pc: &mut u64, end: &mut u64, i_base: &mut u64, f_base: &mut u64, v_base: &mut u64, slot_base: &mut u64) -> u8 {
let r: Result<u8, RuntimeError> = match 'try_26: {
let ret_val: Val = if flags == BANK_I {
let iv: i64 = vm.i_regs[(*i_base + a) as usize];
if vm_i64_in_i53(iv) {
Val::int(iv)
} else {
Val::float(iv as f64)
}
} else if flags == BANK_F {
Val::num(vm.f_regs[(*f_base + a) as usize])
} else if flags == BANK_V {
match vm_pin_vreg(vm, *v_base + a) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
vm_take_vreg(vm, *v_base + a)
} else {
Val::uninit()
};
Ok(if vm.frames.is_empty() {
vm_clear_val_slot(&mut vm.str_pool, ret_val);
vm_unwind_iters_to(vm, 0);
Ok(1)
} else {
let fidx: u64 = vm.frames.len() as u64 - 1;
let cf: CallFrame = vm.frames[fidx as usize];
vm.frames.truncate(fidx as usize);
vm_unwind_iters_to(vm, cf.iter_base as u64);
vm_release_locals_to(vm, *slot_base);
vm_release_vregs_to(vm, *v_base);
vm.i_regs.truncate(*i_base as usize);
vm.f_regs.truncate(*f_base as usize);
*i_base = cf.i_base as u64;
*f_base = cf.f_base as u64;
*v_base = cf.v_base as u64;
*slot_base = cf.slot_base as u64;
*pc = cf.ret_pc as u64;
*end = if vm.frames.is_empty() {
root_end as u64
} else {
vm.prog.funcs[vm.frames[vm.frames.len() - 1].func_id as u64 as usize].end_pc as u64
};
if cf.ret_reg != NO_RET_REG {
vm_set_vreg(vm, *v_base + cf.ret_reg as u64, ret_val);
} else {
vm_clear_val_slot(&mut vm.str_pool, ret_val);
}
Ok(0)
})
} { Ok(v) => v, Err(e) => Err(e), };
match r {
Ok(c) => c,
Err(e) => {
let _ = vm_set_err(vm, e);
2
},
}
}
