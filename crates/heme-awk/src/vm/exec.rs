//! `apps/bawk2/vm/exec.blood`.
use crate::*;

pub(crate) fn vm_exec_loop(vm: &mut Vm, code: &[Instr], root_entry: u32, root_end: u32, batch_main: bool, rs_byte: u8) -> VmStep {
let mut pc: u64 = root_entry as u64;
let mut end: u64 = root_end as u64;
let (eager_k, only_k): (u32, u32) = if batch_main {
vm_analyze_main_fields(code, pc, end)
} else {
(0, 0)
};
let mut i_base: u64 = 0;
let mut f_base: u64 = 0;
let mut v_base: u64 = 0;
let mut slot_base: u64 = 0;
loop {
if pc >= end {
vm_unwind_if_needed(vm);
if batch_main && vm_next_batch_record(vm, rs_byte) {
pc = root_entry as u64;
end = root_end as u64;
i_base = 0;
f_base = 0;
v_base = 0;
slot_base = 0;
continue;
}
return VmStep::Done;
}
let cur_pc: u64 = pc;
let pc32: u32 = cur_pc as u32;
let ins: Instr = code[cur_pc as usize];
pc = cur_pc.wrapping_add(1);
match ins.op {
OP_NOP => {},
OP_CONST_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm.prog.i_consts[a as usize];
},
OP_CONST_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.prog.f_consts[a as usize];
},
OP_CONST_S => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let csid: StrId = StrId::from_const(a);
if pc < end && ins.dst != WIDE_OPERAND && code[pc as usize].op == OP_CONCAT_TAKE && (code[pc as usize].flags & 1) != 0 && code[pc as usize].b == ins.dst && code[pc as usize].a != ins.dst && code[pc as usize].a != WIDE_OPERAND && code[pc as usize].dst != WIDE_OPERAND {
if vm_const_s_concat(vm, code[pc as usize], d, csid, v_base) {
pc = pc.wrapping_add(1);
continue;
}
}
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::str_val(csid));
},
OP_CONST_U => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::uninit());
},
OP_MOV_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm.i_regs[i_base.wrapping_add(a) as usize];
},
OP_MOV_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.f_regs[f_base.wrapping_add(a) as usize];
},
OP_MOV_V => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if d != a {
let v: Val = if ins.flags != 0 {
vm_take_vreg(vm, v_base.wrapping_add(a))
} else {
{ let src = vm.v_regs[v_base.wrapping_add(a) as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm_set_vreg(vm, v_base.wrapping_add(d), v);
}
},
OP_I2F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.i_regs[i_base.wrapping_add(a) as usize] as f64;
},
OP_F2I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_f64_to_i64(vm.f_regs[f_base.wrapping_add(a) as usize]);
},
OP_V2I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let a_abs: u64 = v_base.wrapping_add(a);
let v: Val = vm.v_regs[a_abs as usize];
if (ins.flags & 1) == 1 {
if !v.is_rec_span() {
let b: bool = val_to_bool(v, &vm.str_pool, &vm.prog.str_spans);
vm.i_regs[i_base.wrapping_add(d) as usize] = if b {
1
} else {
0
};
} else if !vm_op_v2i_bool(vm, i_base.wrapping_add(d), a_abs) {
return VmStep::Err;
}
} else if v.is_int() {
vm.i_regs[i_base.wrapping_add(d) as usize] = v.as_i64();
} else if v.is_uninit() {
vm.i_regs[i_base.wrapping_add(d) as usize] = 0;
} else if v.is_float() || v.is_strnum() {
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_f64_to_i64(v.as_f64());
} else {
let mut fv: f64 = 0.0;
if !vm_op_vreg_to_num(vm, a_abs, &mut fv) {
return VmStep::Err;
}
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_f64_to_i64(fv);
}
},
OP_V2F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let a_abs: u64 = v_base.wrapping_add(a);
let v: Val = vm.v_regs[a_abs as usize];
if !v.is_rec_span() && !v.is_str() {
vm.f_regs[f_base.wrapping_add(d) as usize] = v.as_f64();
} else {
let mut fv: f64 = 0.0;
if !vm_op_vreg_to_num(vm, a_abs, &mut fv) {
return VmStep::Err;
}
vm.f_regs[f_base.wrapping_add(d) as usize] = fv;
}
if (ins.flags & 0x80) != 0 && v.has_str_id() && v.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, a_abs, v.str_id());
}
},
OP_I2V => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let iv: i64 = vm.i_regs[i_base.wrapping_add(a) as usize];
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), if vm_i64_in_i53(iv) {
Val::int(iv)
} else {
Val::float(iv as f64)
});
},
OP_F2V => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
{ let abs = v_base.wrapping_add(d); let new_val = Val::num(vm.f_regs[f_base.wrapping_add(a) as usize]); vm_set_vreg_non_rec(vm, abs, new_val) };
},
OP_TO_STR => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let a_abs: u64 = if ins.flags == BANK_I {
i_base.wrapping_add(a)
} else if ins.flags == BANK_F {
f_base.wrapping_add(a)
} else {
v_base.wrapping_add(a)
};
if !vm_op_tostr(vm, v_base.wrapping_add(d), a_abs, ins.flags) {
return VmStep::Err;
}
},
OP_PIN_V => {
if ins.flags == 0 {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
if vm.v_regs[v_base.wrapping_add(d) as usize].is_rec_span() && !vm_op_pin_vreg(vm, v_base.wrapping_add(d)) {
return VmStep::Err;
}
} else if vm.live_rec_spans > 0 && !vm_op_pin_all_vregs(vm) {
return VmStep::Err;
}
},
OP_ADD_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_wrap_add(vm.i_regs[i_base.wrapping_add(a) as usize], vm.i_regs[i_base.wrapping_add(b) as usize]);
},
OP_SUB_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_wrap_sub(vm.i_regs[i_base.wrapping_add(a) as usize], vm.i_regs[i_base.wrapping_add(b) as usize]);
},
OP_MUL_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = vm_wrap_mul(vm.i_regs[i_base.wrapping_add(a) as usize], vm.i_regs[i_base.wrapping_add(b) as usize]);
},
OP_DIV_MOD_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
if !vm_op_divmod_f(vm, f_base.wrapping_add(d), f_base.wrapping_add(a), f_base.wrapping_add(b), ins.flags) {
return VmStep::Err;
}
},
OP_ADD_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.f_regs[f_base.wrapping_add(a) as usize] + vm.f_regs[f_base.wrapping_add(b) as usize];
},
OP_SUB_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.f_regs[f_base.wrapping_add(a) as usize] - vm.f_regs[f_base.wrapping_add(b) as usize];
},
OP_MUL_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.f_regs[f_base.wrapping_add(a) as usize] * vm.f_regs[f_base.wrapping_add(b) as usize];
},
OP_NEG_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = neg_f64(vm.f_regs[f_base.wrapping_add(a) as usize]);
},
OP_POW_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.f_regs[f_base.wrapping_add(d) as usize] = awk_pow(vm.f_regs[f_base.wrapping_add(a) as usize], vm.f_regs[f_base.wrapping_add(b) as usize]);
},
OP_CONCAT_APPEND => {
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let d_abs: u64 = v_base.wrapping_add(d as u64);
let a_abs: u64 = v_base.wrapping_add(a as u64);
let has_next: bool = pc < end;
let next_ins: Instr = if has_next {
code[pc as usize]
} else {
Instr { op: 0, flags: 0, dst: 0, a: 0, b: 0 }
};
let lv: Val = vm.v_regs[d_abs as usize];
let rv: Val = vm.v_regs[a_abs as usize];
let mut did_fast: bool = false;
if d_abs != a_abs && lv.has_str_id() && lv.str_id().is_dyn() && rv.has_str_id() && rv.str_id().is_const() {
let lid: StrId = lv.str_id();
let lidx: u64 = lid.index();
let mut rc: u32 = vm.str_pool.refs[lidx as usize];
let mut fused_stg_g: u64 = u64::MAX;
if rc == 2 && has_next && next_ins.op == OP_ST_G && (next_ins.flags & 0x0f) == BANK_V && next_ins.a != WIDE_OPERAND && next_ins.dst != WIDE_OPERAND && next_ins.a as u32 == d {
let ng: u64 = next_ins.dst as u64;
if ng < vm.g_v.len() as u64 && vm.g_v[ng as usize].has_str_id() && vm.g_v[ng as usize].str_id() == lid {
fused_stg_g = ng;
rc = 1;
}
} else if rc == 2 && has_next {
vm_maybe_drop_next_store_alias(vm, pc, true, next_ins, slot_base, d, lid);
rc = vm.str_pool.refs[lidx as usize];
}
if rc == 1 {
let cur_len: u64 = vm.str_pool.bufs[lidx as usize].bytes.len() as u64;
let rs = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, rv.str_id());
if cur_len > 0 && cur_len <= MAX_STR_BYTES && (rs.len() as u64) <= MAX_STR_BYTES.wrapping_sub(cur_len) {
if rs.len() == 1 {
vm.str_pool.hashes[lidx as usize] = 0;
rt::push_byte(&mut vm.str_pool.bufs[lidx as usize].bytes, rs[0]);
} else if !rs.is_empty() {
vm.str_pool.hashes[lidx as usize] = 0;
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, rs);
}
if fused_stg_g != u64::MAX {
if vm.g_v[fused_stg_g as usize].is_strnum() {
vm.g_v[fused_stg_g as usize] = Val::str_val(lid);
}
if (next_ins.flags & 0x10) != 0 {
vm.v_regs[d_abs as usize] = Val::uninit();
vm.str_pool.refs[lidx as usize] = 1;
} else if lv.is_strnum() {
vm.v_regs[d_abs as usize] = Val::str_val(lid);
}
pc = pc.wrapping_add(1);
} else if lv.is_strnum() {
vm.v_regs[d_abs as usize] = Val::str_val(lid);
}
did_fast = true;
}
}
}
if !did_fast && !vm_op_concat_slow(vm, pc, has_next, next_ins, v_base, slot_base, d, d_abs, a_abs, true) {
return VmStep::Err;
}
},
OP_CONCAT_TAKE => {
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let b: u32 = vm_rw(&vm.prog, pc32, 2, ins.b);
let has_next: bool = pc < end;
let next_ins: Instr = if has_next {
code[pc as usize]
} else {
Instr { op: 0, flags: 0, dst: 0, a: 0, b: 0 }
};
if !vm_op_concat_slow(vm, pc, has_next, next_ins, v_base, slot_base, d, v_base.wrapping_add(a as u64), v_base.wrapping_add(b as u64), (ins.flags & 1) != 0) {
return VmStep::Err;
}
},
OP_CMP_I => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
vm.i_regs[i_base.wrapping_add(d) as usize] = if vm_eval_int_rel_tag(ins.flags, vm.i_regs[i_base.wrapping_add(a) as usize], vm.i_regs[i_base.wrapping_add(b) as usize]) {
1
} else {
0
};
},
OP_CMP_F => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let c: bool = vm_eval_float_rel_tag(ins.flags, vm.f_regs[f_base.wrapping_add(a) as usize], vm.f_regs[f_base.wrapping_add(b) as usize]);
vm.i_regs[i_base.wrapping_add(d) as usize] = if c {
1
} else {
0
};
if pc < end && ins.dst != WIDE_OPERAND && code[pc as usize].op == OP_JMP_FALSE && code[pc as usize].dst == ins.dst {
pc = if c {
pc.wrapping_add(1)
} else {
decode_jump_target(code[pc as usize].a, code[pc as usize].b) as u64
};
}
},
OP_CMP_V => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let a_abs: u64 = v_base.wrapping_add(a);
let b_abs: u64 = v_base.wrapping_add(b);
let rel_tag: u8 = ins.flags & 0x3f;
let va0: Val = vm.v_regs[a_abs as usize];
let vb0: Val = vm.v_regs[b_abs as usize];
if !va0.has_str_id() && !va0.is_rec_span() && !vb0.has_str_id() && !vb0.is_rec_span() {
let c: bool = if va0.is_int() && vb0.is_int() {
vm_eval_int_rel_tag(rel_tag, va0.as_i64(), vb0.as_i64())
} else {
vm_eval_float_rel_tag(rel_tag, va0.as_f64(), vb0.as_f64())
};
vm.i_regs[i_base.wrapping_add(d) as usize] = if c {
1
} else {
0
};
} else if !vm_op_cmpv_slow(vm, ins.flags, i_base.wrapping_add(d), a_abs, b_abs) {
return VmStep::Err;
}
},
OP_CMP_FIELD_NUM => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let mut k: u32 = a;
if (ins.flags & 0x10) == 0 {
if !{ let raw = vm.i_regs[i_base.wrapping_add(a as u64) as usize]; vm_op_check_field_idx(vm, raw, &mut k) } {
return VmStep::Err;
}
}
let rel: RelOp = vm_rel_from_tag(ins.flags & 0x0f);
let fb: f64 = vm.f_regs[f_base.wrapping_add(b) as usize];
let c: bool = if k > 0 && k == only_k && !vm.rec.is_owned && !vm.rec.split_done && vm.rec.fields.is_empty() {
let r0 = &(&*vm.reader.buf)[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let (flo, fhi) = vm_find_only_field(vm.rec.saved_fs, r0, k);
if flo < fhi {
{ let bytes = &r0[flo as usize..fhi as usize]; let enc = vm.enc; vm_cmp_field_bytes_vs_num(rel, fb, bytes, true, &mut vm.scratch_a, &vm.convfmt, enc) }
} else if matches!(vm.rec.saved_fs, FsSnap::DefaultSpace) {
eval_float_rel(rel, 0.0, fb)
} else {
vm_exec_cmp_field_num(vm, rel, k, fb)
}
} else {
vm_exec_cmp_field_num(vm, rel, k, fb)
};
vm.i_regs[i_base.wrapping_add(d) as usize] = if c {
1
} else {
0
};
if pc < end && ins.dst != WIDE_OPERAND && code[pc as usize].op == OP_JMP_FALSE && code[pc as usize].dst == ins.dst {
pc = if c {
pc.wrapping_add(1)
} else {
decode_jump_target(code[pc as usize].a, code[pc as usize].b) as u64
};
}
},
OP_JMP => {
pc = decode_jump_target(ins.a, ins.b) as u64;
},
OP_JMP_TRUE => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
if vm.i_regs[i_base.wrapping_add(d) as usize] != 0 {
pc = decode_jump_target(ins.a, ins.b) as u64;
}
},
OP_JMP_FALSE => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
if vm.i_regs[i_base.wrapping_add(d) as usize] == 0 {
pc = decode_jump_target(ins.a, ins.b) as u64;
}
},
OP_ENTER_NUM_LOOP => {
let pidx: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let exit_pc: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_enter_num_loop(vm, pidx, f_base, exit_pc, &mut pc) {
return VmStep::Err;
}
},
OP_CALL_FN => {
let fn_id: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let cs_id: u32 = vm_rw(&vm.prog, pc32, 2, ins.b);
if !vm_op_call_fn(vm, fn_id, cs_id, &mut pc, &mut end, &mut i_base, &mut f_base, &mut v_base, &mut slot_base) {
return VmStep::Err;
}
},
OP_RET => {
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let st: u8 = vm_op_ret(vm, a, ins.flags, root_end, &mut pc, &mut end, &mut i_base, &mut f_base, &mut v_base, &mut slot_base);
if st == 2 {
return VmStep::Err;
}
if st == 1 {
if batch_main && vm_next_batch_record(vm, rs_byte) {
pc = root_entry as u64;
end = root_end as u64;
i_base = 0;
f_base = 0;
v_base = 0;
slot_base = 0;
continue;
}
return VmStep::Done;
}
},
OP_LD_G => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if ins.flags == BANK_F {
vm.f_regs[f_base.wrapping_add(d) as usize] = vm.g_f[a as usize];
} else if (ins.flags & 0x0f) == BANK_F {
if pc.wrapping_add(6) < end && ins.dst != WIDE_OPERAND && ins.a != WIDE_OPERAND && (code[pc as usize].op == OP_CMP_V || code[pc as usize].op == OP_LD_G) {
let npc: u64 = vm_try_counted_for(vm, code, cur_pc, end, a, ins.dst, i_base, f_base, v_base);
if npc != u64::MAX {
pc = npc;
continue;
}
}
let v: Val = if vm.g_f_init[a as usize] != 0 {
Val::num(vm.g_f[a as usize])
} else {
Val::uninit()
};
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), v);
} else {
let v = if (ins.flags & LOAD_TAKE) != 0 {
move_slot(&mut vm.g_v[a as usize])
} else {
{ let src = vm.g_v[a as usize]; copy_slot(&mut vm.str_pool, src) }
};
vm_set_vreg(vm, v_base.wrapping_add(d), v);
}
},
OP_ST_G => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if (ins.flags & 0x0f) == BANK_F {
vm.g_f[d as usize] = vm.f_regs[f_base.wrapping_add(a) as usize];
if (ins.flags & 0x20) != 0 {
vm.g_f_init[d as usize] = 1;
}
if pc < end && code[pc as usize].op == OP_JMP {
pc = decode_jump_target(code[pc as usize].a, code[pc as usize].b) as u64;
}
} else {
let a_abs: u64 = v_base.wrapping_add(a);
let take_a: bool = (ins.flags & 0x10) != 0;
let av: Val = vm.v_regs[a_abs as usize];
if av.is_rec_span() {
if !vm_stg_recspan_inplace(vm, d, a_abs, av, take_a) {
if !vm_op_pin_vreg(vm, a_abs) {
return VmStep::Err;
}
let v: Val = if take_a {
vm_take_vreg(vm, a_abs)
} else {
{ let src = vm.v_regs[a_abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
replace_slot(&mut vm.str_pool, &mut vm.g_v[d as usize], v);
}
} else {
let v: Val = if take_a {
vm_take_vreg(vm, a_abs)
} else {
copy_slot(&mut vm.str_pool, av)
};
replace_slot(&mut vm.str_pool, &mut vm.g_v[d as usize], v);
}
}
},
OP_LD_L => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if (ins.flags & VM_LDL_PEEK) != 0 {
vm_op_ldl_peek(vm, v_base.wrapping_add(d), slot_base.wrapping_add(a));
} else if !vm_op_ldl(vm, v_base.wrapping_add(d), slot_base.wrapping_add(a), ins.flags) {
return VmStep::Err;
}
},
OP_ST_L => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_stl(vm, slot_base.wrapping_add(d), v_base.wrapping_add(a), ins.flags) {
return VmStep::Err;
}
},
OP_LD_SPEC => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
if a == VM_SPEC_NR && (vm.ov_mask & 1) == 0 {
let nr_i: i64 = vm.nr;
if (ins.flags & 0x10) != 0 {
vm.i_regs[i_base.wrapping_add(d) as usize] = nr_i;
} else {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), if vm_i64_in_i53(nr_i) {
Val::int(nr_i)
} else {
Val::float(nr_i as f64)
});
}
} else if a == VM_SPEC_NF && (vm.ov_mask & 4) == 0 {
let mut nf_i: i64 = -1;
if only_k == u32::MAX && !vm.rec.is_owned && !vm.rec.split_done && vm.rec.fields.is_empty() {
nf_i = vm_count_fields_fast(&(&*vm.reader.buf)[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize], vm.rec.saved_fs);
}
if nf_i < 0 {
if !vm.rec.split_done {
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
nf_i = vm.rec.fields.len() as u64 as i64;
}
if (ins.flags & 0x10) != 0 {
vm.i_regs[i_base.wrapping_add(d) as usize] = nf_i;
} else {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(nf_i));
}
} else if a == VM_SPEC_FNR && (vm.ov_mask & 2) == 0 {
let fnr_i: i64 = vm.fnr;
if (ins.flags & 0x10) != 0 {
vm.i_regs[i_base.wrapping_add(d) as usize] = fnr_i;
} else {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), if vm_i64_in_i53(fnr_i) {
Val::int(fnr_i)
} else {
Val::float(fnr_i as f64)
});
}
} else if a == VM_SPEC_SUBSEP && (ins.flags & 0x10) == 0 && vm.prog.default_subsep_const != 0 && vm.subsep.len() == 1 && (&vm.subsep)[0] == 0x1c {
{ let abs = v_base.wrapping_add(d); let new_val = Val::str_val(StrId::from_const(vm.prog.default_subsep_const)); vm_set_vreg_non_rec(vm, abs, new_val) };
} else if !vm_op_ldspec(vm, d, a, ins.flags, i_base, v_base) {
return VmStep::Err;
}
},
OP_ST_SPEC => {
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_stspec(vm, d, v_base.wrapping_add(a)) {
return VmStep::Err;
}
},
OP_LD_FLD_V => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let mut k: u32 = a;
if (ins.flags & 1) == 0 {
let raw: i64 = vm.i_regs[i_base.wrapping_add(a as u64) as usize];
if raw < 0 || raw > MAX_FIELD_INDEX as i64 {
return vm_fail_msg(vm, "trying to access out of range field");
}
k = raw as u32;
}
if k == 0 {
if (ins.flags & 1) != 0 && pc.wrapping_add(1) < end && ins.dst != WIDE_OPERAND && code[pc as usize].op == OP_CONST_S && code[pc.wrapping_add(1) as usize].op == OP_CALL_BUILTIN {
let npc: u64 = vm_ldfld0_index(vm, code, pc, end, ins.dst, f_base, v_base);
if npc != 0 {
pc = npc;
continue;
}
}
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
{ let abs = v_base.wrapping_add(d); let new_val = Val::rec_span(0, vm.rec.gen_); vm_set_vreg_rec_span(vm, abs, new_val) };
} else {
if k == only_k && pc < end && ins.dst != WIDE_OPERAND && !vm.rec.is_owned && !vm.rec.split_done && vm.rec.fields.is_empty() && ((code[pc as usize].op == OP_CONST_F && pc.wrapping_add(1) < end && code[pc.wrapping_add(1) as usize].op == OP_ARR_ADD) || (code[pc as usize].op == OP_CALL_BUILTIN && code[pc as usize].flags == (VM_BUILTIN_LENGTH | 0x80))) {
let npc: u64 = vm_ldfld_only_fused(vm, code, pc, end, ins.dst, v_base.wrapping_add(d), k, f_base, v_base);
if npc != 0 {
pc = npc;
continue;
}
}
if !vm.rec.split_done && (vm.rec.fields.len() as u64) < k as u64 {
let want_k: u32 = if vm.rec.fields.is_empty() && eager_k > k {
eager_k
} else {
k
};
{ let enc = vm.enc; vm.rec.ensure_field(want_k, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
if k as u64 > vm.rec.fields.len() as u64 {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::uninit());
} else {
{ let abs = v_base.wrapping_add(d); let new_val = Val::rec_span(k, vm.rec.gen_); vm_set_vreg_rec_span(vm, abs, new_val) };
}
}
},
OP_LD_FLD_NUM => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let mut k: u32 = a;
if (ins.flags & 1) == 0 {
let raw: i64 = vm.i_regs[i_base.wrapping_add(a as u64) as usize];
if raw < 0 || raw > MAX_FIELD_INDEX as i64 {
return vm_fail_msg(vm, "trying to access out of range field");
}
k = raw as u32;
}
if k > 0 && k == only_k && !vm.rec.is_owned && !vm.rec.split_done && vm.rec.fields.is_empty() {
let r0 = &(&*vm.reader.buf)[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let (flo, fhi) = vm_find_only_field(vm.rec.saved_fs, r0, k);
if flo != u64::MAX {
vm.f_regs[f_base.wrapping_add(d) as usize] = if flo < fhi {
parse_field_f64_fast(&r0[flo as usize..fhi as usize])
} else {
0.0
};
} else {
vm.f_regs[f_base.wrapping_add(d) as usize] = vm_field_to_num(vm, k);
}
} else if k > 0 && !vm.rec.is_owned {
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
if !vm.rec.split_done && (vm.rec.fields.len() as u64) < k as u64 {
let want_k: u32 = if vm.rec.fields.is_empty() && eager_k > k {
eager_k
} else {
k
};
{ let enc = vm.enc; vm.rec.ensure_field(want_k, rbuf, &mut vm.re_cache, enc) };
}
let fidx: u64 = k.wrapping_sub(1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
vm.f_regs[f_base.wrapping_add(d) as usize] = 0.0;
} else {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
let blo: u64 = vm.rec.borrow_lo;
let rlen: u64 = vm.rec.borrow_hi.wrapping_sub(blo);
let flo: u64 = fr.lo;
let fhi: u64 = fr.hi();
vm.f_regs[f_base.wrapping_add(d) as usize] = if flo < fhi && fhi <= rlen {
parse_field_f64_fast(&rbuf[blo.wrapping_add(flo) as usize..blo.wrapping_add(fhi) as usize])
} else {
0.0
};
} else {
vm.f_regs[f_base.wrapping_add(d) as usize] = vm_field_to_num(vm, k);
}
}
} else {
vm.f_regs[f_base.wrapping_add(d) as usize] = vm_field_to_num(vm, k);
}
},
OP_ST_FLD => {
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_stfld(vm, d, v_base.wrapping_add(a), ins.flags, i_base) {
return VmStep::Err;
}
},
OP_INC_FLD => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
if !vm_op_incfld(vm, f_base.wrapping_add(d), a, ins.flags, i_base) {
return VmStep::Err;
}
},
OP_NEXT_REC => {
if matches!(vm.phase, ExecPhase::Begin) {
return vm_fail_msg(vm, "next is illegal inside a BEGIN rule");
}
if matches!(vm.phase, ExecPhase::End) {
return vm_fail_msg(vm, "next is illegal inside an END rule");
}
vm_unwind_if_needed(vm);
if batch_main && vm_next_batch_record(vm, rs_byte) {
pc = root_entry as u64;
end = root_end as u64;
i_base = 0;
f_base = 0;
v_base = 0;
slot_base = 0;
continue;
}
return VmStep::NextRec;
},
OP_NEXT_FILE => {
if matches!(vm.phase, ExecPhase::Begin) {
return vm_fail_msg(vm, "nextfile is illegal inside a BEGIN rule");
}
if matches!(vm.phase, ExecPhase::End) {
return vm_fail_msg(vm, "nextfile is illegal inside an END rule");
}
vm_unwind_if_needed(vm);
return VmStep::NextFile;
},
OP_EXIT_PROG => {
if ins.flags == 0 {
vm_unwind_if_needed(vm);
if batch_main && vm_next_batch_record(vm, rs_byte) {
pc = root_entry as u64;
end = root_end as u64;
i_base = 0;
f_base = 0;
v_base = 0;
slot_base = 0;
continue;
}
return VmStep::Done;
}
if ins.flags == 1 {
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
vm.exit_code = vm_i64_to_exit_code(vm.i_regs[i_base.wrapping_add(a) as usize]);
}
vm.exit_requested = true;
vm_unwind_if_needed(vm);
return VmStep::Exit;
},
OP_ARR_LD => {
let ak: u8 = ins.flags & 3;
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let drop_k: bool = (ins.flags & 0x20) != 0;
if ak == VM_ARR_GLOBAL {
let npc: u64 = if pc < end && ins.dst != WIDE_OPERAND && (code[pc as usize].op == OP_CALL_BUILTIN || code[pc as usize].op == OP_ARR_ADD || (!drop_k && code[pc as usize].op == OP_V2F)) {
vm_garr_ld_fused(vm, code, pc, end, ins, v_base.wrapping_add(d), a as u64, v_base.wrapping_add(b), drop_k, f_base, v_base)
} else {
0
};
if npc != 0 {
pc = npc;
} else {
vm_garr_ld(vm, v_base.wrapping_add(d), a as u64, v_base.wrapping_add(b), drop_k);
}
} else {
let kv: Val = vm.v_regs[v_base.wrapping_add(b) as usize];
if !vm_op_arr_ld_slow(vm, ak, v_base.wrapping_add(d), a, kv, slot_base) {
return VmStep::Err;
}
if drop_k && d != b && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, v_base.wrapping_add(b), kv.str_id());
}
}
},
OP_ARR_ST => {
let ak: u8 = ins.flags & 3;
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let b_abs: u64 = v_base.wrapping_add(b);
if vm.v_regs[b_abs as usize].is_rec_span() && !vm_op_pin_vreg(vm, b_abs) {
return VmStep::Err;
}
let copied: Val = if (ins.flags & 0x10) != 0 && b != a {
vm_take_vreg(vm, b_abs)
} else {
{ let src = vm.v_regs[b_abs as usize]; copy_slot(&mut vm.str_pool, src) }
};
let drop_k: bool = (ins.flags & 0x20) != 0;
if ak == VM_ARR_GLOBAL {
vm_garr_st(vm, d as u64, v_base.wrapping_add(a), copied, drop_k);
} else {
let kv: Val = vm.v_regs[v_base.wrapping_add(a) as usize];
if !vm_op_arr_st_slow(vm, ak, d, kv, copied, slot_base) {
return VmStep::Err;
}
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, v_base.wrapping_add(a), kv.str_id());
}
}
},
OP_ARR_ADD => {
let ak: u8 = ins.flags & 3;
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let delta: f64 = vm.f_regs[f_base.wrapping_add(b) as usize];
let drop_k: bool = (ins.flags & 0x20) != 0;
if ak == VM_ARR_GLOBAL {
vm_garr_add(vm, d as u64, v_base.wrapping_add(a), delta, drop_k);
} else {
let kv: Val = vm.v_regs[v_base.wrapping_add(a) as usize];
if !vm_op_arr_add_slow(vm, ak, d, kv, delta, slot_base) {
return VmStep::Err;
}
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, v_base.wrapping_add(a), kv.str_id());
}
}
},
OP_ARR_IN => {
let ak: u8 = ins.flags & 3;
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let drop_k: bool = (ins.flags & 0x20) != 0;
if ak == VM_ARR_GLOBAL {
vm_garr_in(vm, i_base.wrapping_add(d), a as u64, v_base.wrapping_add(b), drop_k);
} else {
let kv: Val = vm.v_regs[v_base.wrapping_add(b) as usize];
if !vm_op_arr_in_slow(vm, ak, i_base.wrapping_add(d), a, kv, slot_base) {
return VmStep::Err;
}
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, v_base.wrapping_add(b), kv.str_id());
}
}
},
OP_ARR_DEL => {
let ak: u8 = ins.flags & 3;
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let drop_k: bool = (ins.flags & 0x20) != 0;
if ak == VM_ARR_GLOBAL {
vm_garr_del(vm, d as u64, v_base.wrapping_add(a), drop_k);
} else {
let kv: Val = vm.v_regs[v_base.wrapping_add(a) as usize];
if !vm_op_arr_del_slow(vm, ak, d, kv, slot_base) {
return VmStep::Err;
}
if drop_k && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, v_base.wrapping_add(a), kv.str_id());
}
}
},
OP_ARR_DEL_ALL => {
let ak: u8 = ins.flags & 3;
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
if !vm_op_arr_del_all(vm, ak, d, slot_base) {
return VmStep::Err;
}
},
OP_ARR_LEN => {
let ak: u8 = ins.flags & 3;
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
if !vm_op_arr_len(vm, ak, ins.flags, i_base.wrapping_add(d), a, slot_base) {
return VmStep::Err;
}
},
OP_FOR_IN_BEG => {
let ak: u8 = ins.flags & 3;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
if !vm_op_forin_beg(vm, ak, a, slot_base) {
return VmStep::Err;
}
},
OP_FOR_IN_NEXT => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_forin_next(vm, i_base.wrapping_add(d), v_base.wrapping_add(a)) {
return VmStep::Err;
}
},
OP_FOR_IN_END => {
if !vm.iters.is_empty() {
{ let target_len = (vm.iters.len() as u64).wrapping_sub(1); vm_unwind_iters_to(vm, target_len) };
}
},
OP_MATCH_CONST => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let hv: Val = vm.v_regs[v_base.wrapping_add(a) as usize];
let neg: bool = (ins.flags & 1) != 0;
vm_op_match_const_slow(vm, i_base.wrapping_add(d), hv, b, neg);
},
OP_MATCH_DYN => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
if !vm_op_match_dyn(vm, i_base.wrapping_add(d), v_base.wrapping_add(a), v_base.wrapping_add(b), (ins.flags & 1) != 0) {
return VmStep::Err;
}
},
OP_SUB_OP => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let b: u8 = (vm_rw(&vm.prog, pc32, 2, ins.b) & 3) as u8;
if !vm_op_sub_op(vm, i_base.wrapping_add(d), a, b, ins.flags, i_base, v_base, slot_base) {
return VmStep::Err;
}
},
OP_PRINT_REC => {
if ins.flags == 0 && !vm.rec.rec0_dirty && !vm.rec.is_owned && !vm.streams.stdout.epipe_hit {
let rbuf = &vm.reader.buf[..];
let hi: u64 = vm.rec.borrow_hi;
let ors_v = &vm.ors[..];
if ors_v.len() == 1 && hi < rbuf.len() as u64 && rbuf[hi as usize] == ors_v[0] {
let lo: u64 = vm.rec.borrow_lo;
let rlen: u64 = hi.wrapping_sub(lo).wrapping_add(1);
let plen: u64 = vm.streams.stdout.pending_len;
if plen > 0 && vm.streams.stdout.pending_reader_id == vm.reader.id && vm.streams.stdout.pending_buf_gen == vm.reader.buf_gen && vm.streams.stdout.pending_lo.wrapping_add(plen) == lo && (vm.streams.stdout.buf.len() as u64).wrapping_add(plen).wrapping_add(rlen) < OUT_BUF_CAP {
vm.streams.stdout.pending_len = plen.wrapping_add(rlen);
} else {
let st: u8 = vm_op_print_rec_queue(vm, lo, rlen);
if st == 1 {
return VmStep::Exit;
}
if st == 2 {
return VmStep::Err;
}
}
} else {
let st: u8 = vm_op_print_rec_slow(vm, pc32, ins.dst, ins.flags, v_base);
if st == 1 {
return VmStep::Exit;
}
if st == 2 {
return VmStep::Err;
}
}
} else {
let st: u8 = vm_op_print_rec_slow(vm, pc32, ins.dst, ins.flags, v_base);
if st == 1 {
return VmStep::Exit;
}
if st == 2 {
return VmStep::Err;
}
}
},
OP_PRINT_ARGS => {
let base_rel: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
let argc: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let st: u8 = vm_op_print_args(vm, pc32, ins.dst, base_rel, argc, ins.flags, v_base);
if st == 1 {
return VmStep::Exit;
}
if st == 2 {
return VmStep::Err;
}
},
OP_PRINT_FMT => {
let d: u32 = vm_rw(&vm.prog, pc32, 0, ins.dst);
let base_rel: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let argc: u64 = vm_rw(&vm.prog, pc32, 2, ins.b) as u64;
let st: u8 = vm_op_print_fmt(vm, d, base_rel, argc, ins.flags, v_base);
if st == 1 {
return VmStep::Exit;
}
if st == 2 {
return VmStep::Err;
}
},
OP_GETLINE => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u64 = vm_rw(&vm.prog, pc32, 1, ins.a) as u64;
if !vm_op_getline(vm, i_base.wrapping_add(d), a, ins.flags, i_base, v_base, slot_base) {
return VmStep::Err;
}
},
OP_CALL_BUILTIN => {
let d: u64 = vm_rw(&vm.prog, pc32, 0, ins.dst) as u64;
let a: u32 = vm_rw(&vm.prog, pc32, 1, ins.a);
let b: u32 = vm_rw(&vm.prog, pc32, 2, ins.b);
let btag: u8 = ins.flags & 0x7f;
if btag == VM_BUILTIN_LENGTH && b == 0 {
let n: u64 = if let Some(rv) = vm.rec.rec0_val {
vm_val_char_len(vm, rv)
} else {
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
utf_char_len(vm_rec0_slice(&vm.rec, &*vm.reader.buf), vm.enc)
};
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(n as i64));
} else if btag == VM_BUILTIN_LENGTH && b == 1 {
let a_abs: u64 = v_base.wrapping_add(a as u64);
if vm.v_regs[a_abs as usize].tag == 5 {
let fk: u32 = vm.v_regs[a_abs as usize].id;
if fk == 0 && matches!(vm.rec.rec0_val, None) {
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
let n: u64 = utf_char_len(vm_rec0_slice(&vm.rec, &*vm.reader.buf), vm.enc);
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(n as i64));
} else {
let lv: Val = vm.v_regs[a_abs as usize];
let n: u64 = vm_val_char_len(vm, lv);
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(n as i64));
}
} else if vm.v_regs[a_abs as usize].has_str_id() {
let lv: Val = vm.v_regs[a_abs as usize];
let sid: StrId = lv.str_id();
let n: u64 = if matches!(vm.enc, Encoding::Single) {
vm.str_pool.len_of(&vm.prog.str_spans, sid)
} else if sid.is_const() {
utf_char_len(const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid), vm.enc)
} else {
utf_char_len(vm.str_pool.dyn_slice(sid), vm.enc)
};
if (ins.flags & 0x80) != 0 && d != a as u64 && sid.is_dyn() {
let sidx: u64 = sid.index();
let rc: u32 = vm.str_pool.refs[sidx as usize];
if rc > 1 && rc != u32::MAX {
vm.str_pool.refs[sidx as usize] = rc.wrapping_sub(1);
vm.v_regs[a_abs as usize] = Val::uninit();
} else {
vm_drop_dyn_vreg_slow(vm, a_abs, sid);
}
}
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(n as i64));
} else if vm.v_regs[a_abs as usize].is_uninit() {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::int(0));
} else if !vm_op_builtin_slow(vm, v_base.wrapping_add(d), a, b, btag, v_base, slot_base) {
return VmStep::Err;
}
} else if btag == VM_BUILTIN_SPLIT {
if !vm_op_split_fast(vm, v_base.wrapping_add(d), a as u64, v_base) {
if !vm_op_builtin_slow(vm, v_base.wrapping_add(d), a, b, btag, v_base, slot_base) {
return VmStep::Err;
}
}
let aoff: u64 = a as u64;
let af: u32 = vm.prog.aux[aoff.wrapping_add(2) as usize];
let sbase: u64 = vm.prog.aux[aoff as usize] as u64;
if (af & 8) != 0 && d != sbase {
vm_drop_dyn_vreg(vm, v_base.wrapping_add(sbase));
}
if (af & 16) != 0 && d != sbase.wrapping_add(1) {
vm_drop_dyn_vreg(vm, v_base.wrapping_add(sbase).wrapping_add(1));
}
} else {
let h: u8 = if btag == VM_BUILTIN_INDEX {
if vm_fast_index(vm, v_base.wrapping_add(d), v_base.wrapping_add(a as u64)) {
1
} else {
0
}
} else if btag == VM_BUILTIN_SUBSTR {
vm_fast_substr(vm, code, pc, end, ins.dst, v_base.wrapping_add(d), v_base.wrapping_add(a as u64), b as u64, f_base, v_base)
} else if btag == VM_BUILTIN_TOLOWER || btag == VM_BUILTIN_TOUPPER {
vm_fast_case(vm, code, pc, end, ins.dst, btag == VM_BUILTIN_TOLOWER, v_base.wrapping_add(d), v_base.wrapping_add(a as u64), f_base, v_base)
} else {
0
};
if h == 0 && !vm_op_builtin_slow(vm, v_base.wrapping_add(d), a, b, btag, v_base, slot_base) {
return VmStep::Err;
}
let keep_d: u64 = if h == 2 || h == 4 {
code[pc as usize].dst as u64
} else if h == 3 {
u64::MAX
} else {
d
};
if (ins.flags & 0x80) != 0 && b >= 1 && keep_d != a as u64 {
vm_drop_dyn_vreg(vm, v_base.wrapping_add(a as u64));
}
if h == 4 {
pc = pc.wrapping_add(5);
} else if h >= 2 {
pc = pc.wrapping_add(1);
}
}
},
_ => return vm_fail_msg(vm, "invalid bytecode opcode"),
}
}
}

pub(crate) fn vm_exec_rule_batch(vm: &mut Vm, code: &[Instr], root_entry: u32, root_end: u32, batch_main: bool, rs_byte: u8) -> Result<VmStep, RuntimeError> {
let st: VmStep = vm_exec_loop(vm, code, root_entry, root_end, batch_main, rs_byte);
if matches!(st, VmStep::Err) {
return Err(vm_take_pending_err(vm));
}
Ok(st)
}

pub(crate) fn vm_exec_rule(vm: &mut Vm, code: &[Instr], root_entry: u32, root_end: u32) -> Result<VmStep, RuntimeError> {
vm_exec_rule_batch(vm, code, root_entry, root_end, false, 0)
}
