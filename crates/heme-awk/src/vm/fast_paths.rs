//! `apps/bawk2/vm/fast_paths.blood`.
use crate::*;

#[inline]
pub(crate) fn vm_try_num_i64(v: Val) -> Option<i64> {
if v.is_int() {
return Some(v.as_i64());
}
if v.is_float() || v.is_strnum() {
return Some(vm_f64_to_i64(v.as_f64()));
}
if v.is_uninit() {
return Some(0);
}
None
}

pub(crate) fn vm_fast_index(vm: &mut Vm, d_abs: u64, base: u64) -> bool {
let va: Val = vm.v_regs[base as usize];
let vb: Val = vm.v_regs[base.wrapping_add(1) as usize];
if !vb.has_str_id() {
return false;
}
let mut sk: u8 = 0;
let mut slo: u64 = 0;
let mut shi: u64 = 0;
let mut asid: StrId = STR_EMPTY;
if let Some((lo, hi)) = vm_unmod_rec_range(vm, va, true) {
sk = 1;
slo = lo;
shi = hi;
} else if va.has_str_id() {
asid = va.str_id();
sk = if asid.is_const() {
2
} else {
3
};
} else {
return false;
}
let cs = &vm.prog.str_blob[..];
let sp = &vm.prog.str_spans[..];
let bsid: StrId = vb.str_id();
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else if sk == 2 {
const_str_slice(cs, sp, asid)
} else {
vm.str_pool.dyn_slice(asid)
};
let ns = if bsid.is_const() {
const_str_slice(cs, sp, bsid)
} else {
vm.str_pool.dyn_slice(bsid)
};
{ let new_val = Val::int(utf_index(hs, ns, vm.enc) as i64); vm_set_vreg_non_rec(vm, d_abs, new_val) };
true
}

pub(crate) fn vm_fast_case(vm: &mut Vm, code: &[Instr], pc: u64, end: u64, dst_r: u16, is_low: bool, d_abs: u64, base: u64, f_base: u64, v_base: u64) -> u8 {
let va: Val = vm.v_regs[base as usize];
let mut sk: u8 = 0;
let mut slo: u64 = 0;
let mut shi: u64 = 0;
let mut asid: StrId = STR_EMPTY;
if let Some((lo, hi)) = vm_unmod_rec_range(vm, va, true) {
sk = 1;
slo = lo;
shi = hi;
} else if va.has_str_id() {
asid = va.str_id();
sk = if asid.is_const() {
2
} else {
3
};
} else {
return 0;
}
let is_single: bool = matches!(vm.enc, Encoding::Single);
if sk == 3 {
if d_abs == base {
let aidx: u64 = asid.index();
let alen: u64 = vm.str_pool.bufs[aidx as usize].bytes.len() as u64;
if vm.str_pool.refs[aidx as usize] == 1 && alen <= MAX_STR_BYTES && (is_single || rt::bytes::is_ascii(&vm.str_pool.bufs[aidx as usize].bytes)) {
if alen > 0 {
let dst = &mut vm.str_pool.bufs[aidx as usize].bytes[..alen as usize];
utf_ascii_case_inplace(dst, !is_low);
vm.str_pool.hashes[aidx as usize] = 0;
}
vm.v_regs[d_abs as usize] = Val::str_val(asid);
return 1;
}
}
return 0;
}
let hs_len: u64 = if sk == 1 {
shi.wrapping_sub(slo)
} else {
vm.str_pool.len_of(&vm.prog.str_spans, asid)
};
let ascii_ok: bool = is_single || hs_len == 0 || (hs_len <= MAX_STR_BYTES && rt::bytes::is_ascii(if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)
}));
if ascii_ok && pc < end && dst_r != WIDE_OPERAND {
let ni: Instr = code[pc as usize];
if ni.op == OP_CONCAT_TAKE && (ni.flags & 3) == 3 && ni.b == dst_r && ni.a != dst_r && ni.a != WIDE_OPERAND && ni.dst != WIDE_OPERAND {
let la_abs: u64 = v_base.wrapping_add(ni.a as u64);
let lv: Val = vm.v_regs[la_abs as usize];
if lv.has_str_id() && lv.str_id().is_dyn() {
let lid: StrId = lv.str_id();
let lidx: u64 = lid.index();
let olen: u64 = vm.str_pool.bufs[lidx as usize].bytes.len() as u64;
if vm.str_pool.refs[lidx as usize] == 1 && olen <= MAX_STR_BYTES && hs_len <= MAX_STR_BYTES.wrapping_sub(olen) {
if hs_len > 0 {
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)
};
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, hs);
let ds = &mut vm.str_pool.bufs[lidx as usize].bytes[olen as usize..olen.wrapping_add(hs_len) as usize];
utf_ascii_case_inplace(ds, !is_low);
vm.str_pool.hashes[lidx as usize] = 0;
}
vm.v_regs[la_abs as usize] = Val::uninit();
let nd_abs: u64 = v_base.wrapping_add(ni.dst as u64);
if nd_abs != d_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
}
vm_set_vreg_non_rec(vm, nd_abs, Val::str_val(lid));
return 2;
}
}
} else if ni.op == OP_ARR_ADD && hs_len <= 64 && (ni.flags & 3) == VM_ARR_GLOBAL && (ni.flags & 0x20) != 0 && ni.a == dst_r && ni.dst != WIDE_OPERAND && ni.b != WIDE_OPERAND {
let cs = &vm.prog.str_blob[..];
let sp = &vm.prog.str_spans[..];
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else {
const_str_slice(cs, sp, asid)
};
let mut sbuf: [u8; 64] = [0u8; 64];
let lo_b: u8 = if is_low {
65
} else {
97
};
let hi_b: u8 = lo_b.wrapping_add(25);
let mut i: u64 = 0;
while i < hs_len {
let c: u8 = hs[i as usize];
sbuf[i as usize] = if c >= lo_b && c <= hi_b {
c ^ 32
} else {
c
};
i = i.wrapping_add(1);
}
let _ = { let _ = &vm.globals_arr[ni.dst as u64 as usize]; let key = &sbuf[..hs_len as usize]; let sip = vm.sip_key; let delta = vm.f_regs[f_base.wrapping_add(ni.b as u64) as usize]; vm.globals_arr[ni.dst as u64 as usize].ensure_add_num_h(&mut vm.str_pool, key, 0, sip, delta, cs, sp) };
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
return 3;
} else if ni.op == OP_PRINT_ARGS && ni.flags == 0 && ni.a == dst_r && ni.b == 1 && hs_len <= 32 && pc.wrapping_add(1) < end && code[pc.wrapping_add(1) as usize].op == OP_EXIT_PROG && code[pc.wrapping_add(1) as usize].flags == 0 && vm.ors.len() == 1 && !vm.streams.stdout.epipe_hit && vm.streams.stdout.pending_len == 0 {
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)
};
let mut sbuf: [u8; 32] = [0u8; 32];
let lo_b: u8 = if is_low {
65
} else {
97
};
let hi_b: u8 = lo_b.wrapping_add(25);
for i in 0..hs_len {
let c: u8 = hs[i as usize];
sbuf[i as usize] = if c >= lo_b && c <= hi_b {
c ^ 32
} else {
c
};
}
if { let sep = (&vm.ors)[0]; vm.streams.stdout.try_slab_1(&sbuf, 0, hs_len, sep) } {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
return 3;
}
}
}
if hs_len == 0 {
vm_set_vreg_non_rec(vm, d_abs, Val::str_val(STR_EMPTY));
return 1;
}
if hs_len > MAX_STR_BYTES || (!ascii_ok && hs_len > MAX_STR_BYTES / 3) {
return 0;
}
let old: Val = vm.v_regs[d_abs as usize];
let mut in_p: bool = false;
let mut tid: StrId = STR_EMPTY;
if old.has_str_id() && old.str_id().is_dyn() && vm.str_pool.refs[old.str_id().index() as usize] == 1 && (vm.str_pool.bufs[old.str_id().index() as usize].bytes.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
tid = old.str_id();
in_p = true;
} else if !vm.str_pool.free_ids.is_empty() {
let s: u32 = vm.str_pool.free_ids.pop().ok_or(NotFound {}).unwrap_or(0);
vm.str_pool.refs[s as u64 as usize] = 1;
tid = StrId::from_dyn(s);
} else {
return 0;
}
let ti: u64 = tid.index();
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)
};
if ascii_ok {
vm.str_pool.bufs[ti as usize].bytes.clear();
rt::push_bytes(&mut vm.str_pool.bufs[ti as usize].bytes, hs);
let ds = &mut vm.str_pool.bufs[ti as usize].bytes[..hs_len as usize];
utf_ascii_case_inplace(ds, !is_low);
} else if is_low {
{ let enc = vm.enc; utf_tolower_into(hs, enc, &mut vm.str_pool.bufs[ti as usize].bytes) };
} else {
{ let enc = vm.enc; utf_toupper_into(hs, enc, &mut vm.str_pool.bufs[ti as usize].bytes) };
}
vm.str_pool.hashes[ti as usize] = 0;
if in_p {
vm.v_regs[d_abs as usize] = Val::str_val(tid);
} else {
vm_set_vreg_non_rec(vm, d_abs, Val::str_val(tid));
}
1
}

pub(crate) fn vm_fast_substr(vm: &mut Vm, code: &[Instr], pc: u64, end: u64, ins_dst: u16, d_abs: u64, base: u64, argc: u64, f_base: u64, v_base: u64) -> u8 {
let va: Val = vm.v_regs[base as usize];
let Some(st_pos) = vm_try_num_i64(vm.v_regs[base.wrapping_add(1) as usize]) else {
return 0;
};
let max_c: i64 = if argc == 3 {
let Some(mc) = vm_try_num_i64(vm.v_regs[base.wrapping_add(2) as usize]) else {
return 0;
};
mc
} else {
i64::MAX
};
let mut sk: u8 = 0;
let mut slo: u64 = 0;
let mut shi: u64 = 0;
let mut asid: StrId = STR_EMPTY;
if let Some((lo, hi)) = vm_unmod_rec_range(vm, va, true) {
sk = 1;
slo = lo;
shi = hi;
} else if va.has_str_id() {
asid = va.str_id();
sk = if asid.is_const() {
2
} else {
3
};
} else {
return 0;
}
let mut lo: u64 = 0;
let mut hi: u64 = 0;
// `sk == 1u8` is a live unmodified subslice of `reader.buf[borrow_lo..borrow_hi]` for `rec.gen`.
// When `rec0_clen` equals the byte length, every character unit in `$0` (and any subslice) is 1 byte.
let byte_indexed: bool = matches!(vm.enc, Encoding::Single) || (sk == 1 && !vm.rec.is_owned && matches!(vm.rec0_clen_gen, Some(cg) if cg == vm.rec.gen_ && vm.rec0_clen == vm.rec.borrow_hi.wrapping_sub(vm.rec.borrow_lo)));
if byte_indexed {
let hlen: u64 = if sk == 1 {
shi.wrapping_sub(slo)
} else if sk == 3 {
vm.str_pool.bufs[asid.index() as usize].bytes.len() as u64
} else {
vm.str_pool.len_of(&vm.prog.str_spans, asid)
};
if max_c > 0 && hlen > 0 {
let p0: u64 = if st_pos <= 1 {
0
} else {
st_pos.wrapping_sub(1) as u64
};
if p0 < hlen {
let av: u64 = hlen.wrapping_sub(p0);
let w: u64 = max_c as u64;
lo = p0;
hi = p0.wrapping_add((if w < av {
w
} else {
av
}));
}
}
} else {
let hs = if sk == 1 {
&vm.reader.buf[slo as usize..shi as usize]
} else if sk == 2 {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)
} else {
vm.str_pool.dyn_slice(asid)
};
let (ulo, uhi) = utf_substr_range(hs, st_pos, max_c, vm.enc);
lo = ulo;
hi = uhi;
}
let slen: u64 = hi.wrapping_sub(lo);
if pc < end && ins_dst != WIDE_OPERAND {
let ni: Instr = code[pc as usize];
if ni.op == OP_CALL_BUILTIN && (ni.flags & 0x7f) == VM_BUILTIN_LENGTH && (ni.flags & 0x80) != 0 && ni.a == ins_dst && ni.b == 1 && ni.dst != WIDE_OPERAND {
if slen > MAX_STR_BYTES {
return 0;
}
let clen: u64 = if byte_indexed || slen == 0 {
slen
} else {
let ss = if sk == 1 {
&vm.reader.buf[slo.wrapping_add(lo) as usize..slo.wrapping_add(hi) as usize]
} else if sk == 2 {
&const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)[lo as usize..hi as usize]
} else {
&vm.str_pool.dyn_slice(asid)[lo as usize..hi as usize]
};
utf_char_len(ss, vm.enc)
};
let nd: u64 = v_base.wrapping_add(ni.dst as u64);
if nd != d_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
}
vm_set_vreg_non_rec(vm, nd, Val::int(clen as i64));
if pc.wrapping_add(4) < end && code[pc.wrapping_add(1) as usize].op == OP_LD_G && code[pc.wrapping_add(2) as usize].op == OP_V2F && code[pc.wrapping_add(3) as usize].op == OP_ADD_F && code[pc.wrapping_add(4) as usize].op == OP_ST_G {
let n1: Instr = code[pc.wrapping_add(1) as usize];
let n2: Instr = code[pc.wrapping_add(2) as usize];
let n3: Instr = code[pc.wrapping_add(3) as usize];
let n4: Instr = code[pc.wrapping_add(4) as usize];
if n1.flags == BANK_F && n1.dst != WIDE_OPERAND && n1.a != WIDE_OPERAND && n2.a == ni.dst && n2.dst != WIDE_OPERAND && n2.dst != n1.dst && n3.dst != WIDE_OPERAND && ((n3.a == n1.dst && n3.b == n2.dst) || (n3.a == n2.dst && n3.b == n1.dst)) && (n4.flags & 0x0f) == BANK_F && n4.dst == n1.a && n4.a == n3.dst {
let gd: u64 = n1.a as u64;
let gv: f64 = vm.g_f[gd as usize];
let sf: f64 = clen as f64;
let rf: f64 = gv + sf;
vm.f_regs[f_base.wrapping_add(n1.dst as u64) as usize] = gv;
vm.f_regs[f_base.wrapping_add(n2.dst as u64) as usize] = sf;
vm.f_regs[f_base.wrapping_add(n3.dst as u64) as usize] = rf;
vm.g_f[gd as usize] = rf;
if (n4.flags & 0x20) != 0 {
vm.g_f_init[gd as usize] = 1;
}
return 4;
}
}
return 2;
}
if sk != 3 && ni.op == OP_CONCAT_TAKE && (ni.flags & 3) == 3 && ni.b == ins_dst && ni.a != ins_dst && ni.a != WIDE_OPERAND && ni.dst != WIDE_OPERAND {
let la_abs: u64 = v_base.wrapping_add(ni.a as u64);
let lv: Val = vm.v_regs[la_abs as usize];
if lv.has_str_id() && lv.str_id().is_dyn() {
let lid: StrId = lv.str_id();
let lidx: u64 = lid.index();
let olen: u64 = vm.str_pool.bufs[lidx as usize].bytes.len() as u64;
if vm.str_pool.refs[lidx as usize] == 1 && olen <= MAX_STR_BYTES && slen <= MAX_STR_BYTES.wrapping_sub(olen) {
if slen > 0 {
let ss = if sk == 1 {
&vm.reader.buf[slo.wrapping_add(lo) as usize..slo.wrapping_add(hi) as usize]
} else {
&const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)[lo as usize..hi as usize]
};
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, ss);
vm.str_pool.hashes[lidx as usize] = 0;
}
vm.v_regs[la_abs as usize] = Val::uninit();
let nd_abs: u64 = v_base.wrapping_add(ni.dst as u64);
if nd_abs != d_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
}
vm_set_vreg_non_rec(vm, nd_abs, Val::str_val(lid));
return 2;
}
}
} else if sk != 3 && ni.op == OP_PRINT_ARGS && ni.flags == 0 && ni.a == ins_dst && ni.b == 1 && slen <= 32 && pc.wrapping_add(1) < end && code[pc.wrapping_add(1) as usize].op == OP_EXIT_PROG && code[pc.wrapping_add(1) as usize].flags == 0 && vm.ors.len() == 1 && !vm.streams.stdout.epipe_hit && vm.streams.stdout.pending_len == 0 {
let ss: &[u8] = if slen == 0 {
b""
} else if sk == 1 {
&vm.reader.buf[slo.wrapping_add(lo) as usize..slo.wrapping_add(hi) as usize]
} else {
&const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)[lo as usize..hi as usize]
};
if { let sep = (&vm.ors)[0]; vm.streams.stdout.try_slab_1(ss, 0, slen, sep) } {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
return 3;
}
}
}
if sk == 3 {
return 0;
}
let sub_s: &[u8] = if slen == 0 {
b""
} else if sk == 1 {
&vm.reader.buf[slo.wrapping_add(lo) as usize..slo.wrapping_add(hi) as usize]
} else {
&const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, asid)[lo as usize..hi as usize]
};
let old: Val = vm.v_regs[d_abs as usize];
if slen > 0 && slen <= MAX_STR_BYTES && old.has_str_id() && old.str_id().is_dyn() {
let oid: StrId = old.str_id();
let oi: u64 = oid.index();
if vm.str_pool.refs[oi as usize] == 1 && (vm.str_pool.bufs[oi as usize].bytes.capacity() as u64) <= STR_POOL_MAX_REUSE_CAP {
vm.str_pool.bufs[oi as usize].bytes.clear();
rt::push_bytes(&mut vm.str_pool.bufs[oi as usize].bytes, sub_s);
vm.str_pool.hashes[oi as usize] = 0;
vm.v_regs[d_abs as usize] = Val::str_val(oid);
return 1;
}
}
if let Some(nid) = vm.str_pool.alloc_reuse_fast(sub_s) {
vm_set_vreg_non_rec(vm, d_abs, Val::str_val(nid));
return 1;
}
0
}

pub(crate) fn vm_garr_ld_fused(vm: &mut Vm, code: &[Instr], pc: u64, end: u64, ins: Instr, d_abs: u64, aid: u64, k_abs: u64, drop_k: bool, f_base: u64, v_base: u64) -> u64 {
let ni: Instr = code[pc as usize];
if ni.op == OP_CALL_BUILTIN && (ni.flags & 0x7f) == VM_BUILTIN_LENGTH && (ni.flags & 0x80) != 0 && ni.a == ins.dst && ni.b == 1 && ni.dst != WIDE_OPERAND && matches!(vm.enc, Encoding::Single) {
let kv: Val = vm.v_regs[k_abs as usize];
if kv.is_int() && vm.globals_arr[aid as usize].split_keys {
let iv: i64 = kv.as_i64();
if iv < 1 {
return 0;
}
let iu0: u64 = (iv - 1) as u64;
if iu0 < vm.globals_arr[aid as usize].entry_count && iu0 < ARR_PAGE_SIZE && !vm.globals_arr[aid as usize].str_id_pages.is_empty() {
let et0: u8 = vm.globals_arr[aid as usize].tag_pages[0][iu0 as usize];
if et0 == ARR_TAG_STR || et0 == ARR_TAG_STRNUM || et0 == ARR_TAG_UNINIT {
let slen: u64 = if et0 == ARR_TAG_UNINIT {
0
} else {
vm.str_pool.len_of(&vm.prog.str_spans, vm.globals_arr[aid as usize].str_id_pages[0][iu0 as usize])
};
let nd_abs: u64 = v_base + ni.dst as u64;
if nd_abs != d_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
}
if pc + 1 < end && code[(pc + 1) as usize].op == OP_V2F && code[(pc + 1) as usize].a == ni.dst && code[(pc + 1) as usize].dst != WIDE_OPERAND {
let n2: Instr = code[(pc + 1) as usize];
let sf: f64 = slen as f64;
vm.f_regs[(f_base + n2.dst as u64) as usize] = sf;
vm_set_vreg_non_rec(vm, nd_abs, if (n2.flags & 0x80) != 0 {
Val::uninit()
} else {
Val::int(slen as i64)
});
if pc + 2 < end && ins.b != WIDE_OPERAND {
let n3: Instr = code[(pc + 2) as usize];
if n3.op == OP_ARR_ADD && (n3.flags & 3) == VM_ARR_GLOBAL && n3.a == ins.b && n3.b == n2.dst && n3.dst != WIDE_OPERAND && ni.dst != ins.b && ins.dst != ins.b {
let cid: u64 = n3.dst as u64;
let iu: u64 = (iv - 1) as u64;
if vm.globals_arr[cid as usize].split_keys && iu < vm.globals_arr[cid as usize].entry_count {
if !vm.globals_arr[cid as usize].add_int_at(iu, slen as i64) {
let _ = vm.globals_arr[cid as usize].add_num_at(&mut vm.str_pool, iu, sf, &vm.prog.str_blob, &vm.prog.str_spans);
}
return pc + 3;
}
}
}
return pc + 2;
}
vm_set_vreg_non_rec(vm, nd_abs, Val::int(slen as i64));
return pc + 1;
}
}
}
return 0;
}
if ni.op == OP_ARR_ADD && (ni.flags & 3) == VM_ARR_GLOBAL && (ni.flags & 0x20) != 0 && ni.a == ins.dst && ni.dst != WIDE_OPERAND && ni.b != WIDE_OPERAND {
let cid: u64 = ni.dst as u64;
let kv: Val = vm.v_regs[k_abs as usize];
if cid != aid && kv.is_int() && vm.globals_arr[aid as usize].split_keys {
let iv: i64 = kv.as_i64();
if iv < 1 {
return 0;
}
let iu0: u64 = (iv - 1) as u64;
if iu0 < vm.globals_arr[aid as usize].entry_count && iu0 < ARR_PAGE_SIZE && !vm.globals_arr[aid as usize].str_id_pages.is_empty() {
let et0: u8 = vm.globals_arr[aid as usize].tag_pages[0][iu0 as usize];
if et0 == ARR_TAG_STR || et0 == ARR_TAG_STRNUM {
let sid: StrId = vm.globals_arr[aid as usize].str_id_pages[0][iu0 as usize];
let cs = &vm.prog.str_blob[..];
let sp = &vm.prog.str_spans[..];
let delta: f64 = vm.f_regs[(f_base + ni.b as u64) as usize];
let eidx: u64 = if sid.is_const() {
{ let _ = &vm.globals_arr[cid as usize]; let key = const_str_slice(cs, sp, sid); let sip = vm.sip_key; vm.globals_arr[cid as usize].ensure_entry_h(key, 0, sip) }
} else {
let pre_h: u64 = if vm.globals_arr[cid as usize].split_keys {
0
} else {
{ let sip = vm.sip_key; let seed_tag = vm.sip_tag; vm.str_pool.hash_dyn(sid, sip, seed_tag) }
};
{ let _ = &vm.globals_arr[cid as usize]; let key = vm.str_pool.dyn_slice(sid); let sip = vm.sip_key; vm.globals_arr[cid as usize].ensure_entry_h(key, pre_h, sip) }
};
let _ = vm.globals_arr[cid as usize].add_num_at(&mut vm.str_pool, eidx, delta, cs, sp);
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
return pc + 1;
}
}
}
return 0;
}
if !drop_k && ni.op == OP_V2F && ni.a == ins.dst && ni.dst != WIDE_OPERAND && ins.a != WIDE_OPERAND && ins.b != WIDE_OPERAND && ins.dst != ins.b && pc + 3 < end {
let f1_r: u16 = ni.dst;
let has_cf: bool = pc + 4 < end && code[(pc + 1) as usize].op == OP_CONST_F && code[(pc + 1) as usize].dst != WIDE_OPERAND && code[(pc + 1) as usize].a != WIDE_OPERAND && code[(pc + 1) as usize].dst != f1_r;
let si: u64 = if has_cf {
pc + 2
} else {
pc + 1
};
if si + 2 < end {
let ia: Instr = code[si as usize];
let ib: Instr = code[(si + 1) as usize];
let ic: Instr = code[(si + 2) as usize];
if (ia.op == OP_ADD_F || ia.op == OP_SUB_F) && ia.a == f1_r && ia.dst != WIDE_OPERAND && ia.b != WIDE_OPERAND && (if has_cf {
ia.b == code[(pc + 1) as usize].dst
} else {
ia.b != f1_r
}) && ib.op == OP_F2V && ib.a == ia.dst && ib.dst != WIDE_OPERAND && ib.dst != ins.b && ic.op == OP_ARR_ST && (ic.flags & 3) == VM_ARR_GLOBAL && ic.dst == ins.a && ic.a == ins.b && ic.b == ib.dst {
let dr: f64 = if has_cf {
vm.prog.f_consts[code[(pc + 1) as usize].a as u64 as usize]
} else {
vm.f_regs[(f_base + ia.b as u64) as usize]
};
if !dr.is_nan() {
let kv: Val = vm.v_regs[k_abs as usize];
let eidx: u64 = vm_garr_ensure_fast(vm, aid, kv);
let ep: u64 = eidx >> ARR_PAGE_SHIFT;
let es: u64 = eidx & ARR_PAGE_MASK;
let et: u8 = vm.globals_arr[aid as usize].tag_pages[ep as usize][es as usize];
if et == ARR_TAG_INT || et == ARR_TAG_UNINIT {
let old_v: Val = if et == ARR_TAG_INT {
Val::int(vm.globals_arr[aid as usize].payload_pages[ep as usize][es as usize] as i64)
} else {
Val::uninit()
};
let old_f: f64 = if et == ARR_TAG_INT {
old_v.as_i64() as f64
} else {
0.0
};
let new_f: f64 = if ia.op == OP_ADD_F {
old_f + dr
} else {
old_f - dr
};
let new_v: Val = Val::num(new_f);
vm.globals_arr[aid as usize].tag_pages[ep as usize][es as usize] = if new_v.is_int() {
ARR_TAG_INT
} else {
ARR_TAG_FLOAT
};
vm.globals_arr[aid as usize].payload_pages[ep as usize][es as usize] = new_v.payload;
vm_set_vreg_non_rec(vm, d_abs, old_v);
vm.f_regs[(f_base + f1_r as u64) as usize] = old_f;
if has_cf {
vm.f_regs[(f_base + code[(pc + 1) as usize].dst as u64) as usize] = dr;
}
vm.f_regs[(f_base + ia.dst as u64) as usize] = new_f;
vm_set_vreg_non_rec(vm, v_base + ib.dst as u64, if (ic.flags & 0x10) != 0 {
Val::uninit()
} else {
new_v
});
if (ic.flags & 0x20) != 0 && kv.has_str_id() && kv.str_id().is_dyn() {
vm_drop_dyn_vreg_slow(vm, k_abs, kv.str_id());
}
return si + 3;
}
}
}
}
}
0
}

pub(crate) fn vm_const_s_concat(vm: &mut Vm, ni: Instr, d: u64, csid: StrId, v_base: u64) -> bool {
let la_abs: u64 = v_base.wrapping_add(ni.a as u64);
let lv: Val = vm.v_regs[la_abs as usize];
if !lv.has_str_id() || !lv.str_id().is_dyn() {
return false;
}
let lid: StrId = lv.str_id();
let lidx: u64 = lid.index();
let cl: u64 = vm.str_pool.bufs[lidx as usize].bytes.len() as u64;
let rs = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, csid);
if vm.str_pool.refs[lidx as usize] != 1 || cl > MAX_STR_BYTES || rs.len() as u64 > MAX_STR_BYTES.wrapping_sub(cl) {
return false;
}
if rs.len() == 1 {
rt::push_byte(&mut vm.str_pool.bufs[lidx as usize].bytes, rs[0]);
vm.str_pool.hashes[lidx as usize] = 0;
} else if !rs.is_empty() {
rt::push_bytes(&mut vm.str_pool.bufs[lidx as usize].bytes, rs);
vm.str_pool.hashes[lidx as usize] = 0;
}
vm.v_regs[la_abs as usize] = Val::uninit();
if (ni.flags & 2) == 0 {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(d), Val::str_val(csid));
}
vm_set_vreg_non_rec(vm, v_base.wrapping_add(ni.dst as u64), Val::str_val(lid));
true
}

pub(crate) fn vm_ldfld0_index(vm: &mut Vm, code: &[Instr], pc: u64, end: u64, ins_dst: u16, f_base: u64, v_base: u64) -> u64 {
let n1: Instr = code[pc as usize];
let n2: Instr = code[pc.wrapping_add(1) as usize];
if vm.rec.is_owned || vm.rec.rec0_dirty || n1.dst != ins_dst.wrapping_add(1) || n1.dst == WIDE_OPERAND || n1.a == WIDE_OPERAND {
return 0;
}
if n2.flags != (VM_BUILTIN_INDEX | 0x80) || n2.a != ins_dst || n2.b != 2 || n2.dst == WIDE_OPERAND {
return 0;
}
let nsid: StrId = StrId::from_const(n1.a as u32);
let ns = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, nsid);
let pos: u64 = utf_index(&vm.reader.buf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize], ns, vm.enc);
if n2.dst != ins_dst {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(ins_dst as u64), Val::uninit());
}
if n2.dst != n1.dst {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(n1.dst as u64), Val::str_val(nsid));
}
let pv: Val = Val::int(pos as i64);
vm_set_vreg_non_rec(vm, v_base.wrapping_add(n2.dst as u64), pv);
if pc.wrapping_add(3) < end && code[pc.wrapping_add(2) as usize].op == OP_V2F && code[pc.wrapping_add(2) as usize].a == n2.dst && code[pc.wrapping_add(2) as usize].dst != WIDE_OPERAND {
let n4: Instr = code[pc.wrapping_add(3) as usize];
if n4.op == OP_ST_G && (n4.flags & 0x0f) == BANK_F && n4.a == code[pc.wrapping_add(2) as usize].dst && n4.dst != WIDE_OPERAND {
let pf: f64 = pos as f64;
let gd: u64 = n4.dst as u64;
vm.f_regs[f_base.wrapping_add(code[pc.wrapping_add(2) as usize].dst as u64) as usize] = pf;
vm.g_f[gd as usize] = pf;
if (n4.flags & 0x20) != 0 {
vm.g_f_init[gd as usize] = 1;
}
return pc.wrapping_add(4);
}
} else if pc.wrapping_add(2) < end && code[pc.wrapping_add(2) as usize].op == OP_ST_G && (code[pc.wrapping_add(2) as usize].flags & 0x0f) == BANK_V && code[pc.wrapping_add(2) as usize].a == n2.dst && code[pc.wrapping_add(2) as usize].dst != WIDE_OPERAND {
if (code[pc.wrapping_add(2) as usize].flags & 0x10) != 0 {
vm.v_regs[v_base.wrapping_add(n2.dst as u64) as usize] = Val::uninit();
}
replace_slot(&mut vm.str_pool, &mut vm.g_v[code[pc.wrapping_add(2) as usize].dst as u64 as usize], pv);
return pc.wrapping_add(3);
}
pc.wrapping_add(2)
}

pub(crate) fn vm_try_counted_for(vm: &mut Vm, code: &[Instr], hdr_pc: u64, end: u64, g_i: u64, v_i: u16, i_base: u64, f_base: u64, v_base: u64) -> u64 {
if vm.g_f_init[g_i as usize] == 0 {
return u64::MAX;
}
let cur_f: f64 = vm.g_f[g_i as usize];
if !(cur_f >= 1.0 && cur_f <= 9_007_199_254_740_991.0) {
return u64::MAX;
}
let start_i: i64 = cur_f as i64;
if start_i as f64 != cur_f {
return u64::MAX;
}
let h1: Instr = code[hdr_pc.wrapping_add(1) as usize];
let has_l: bool = h1.op == OP_LD_G && h1.flags == BANK_V && h1.dst != WIDE_OPERAND && h1.a != WIDE_OPERAND && h1.dst != v_i;
let cmp_pc: u64 = if has_l {
hdr_pc.wrapping_add(2)
} else {
hdr_pc.wrapping_add(1)
};
if cmp_pc.wrapping_add(6) >= end {
return u64::MAX;
}
let cmp: Instr = code[cmp_pc as usize];
let jmpf: Instr = code[cmp_pc.wrapping_add(1) as usize];
let rel: u8 = cmp.flags & 0x3f;
if cmp.op != OP_CMP_V || (rel != 2 && rel != 3) || cmp.dst == WIDE_OPERAND || cmp.a != v_i || cmp.b == WIDE_OPERAND || cmp.b == v_i {
return u64::MAX;
}
if (has_l && cmp.b != h1.dst) || jmpf.op != OP_JMP_FALSE || jmpf.dst != cmp.dst {
return u64::MAX;
}
let lim_v: Val = if has_l {
vm.g_v[h1.a as u64 as usize]
} else {
vm.v_regs[v_base.wrapping_add(cmp.b as u64) as usize]
};
if !lim_v.is_int() {
return u64::MAX;
}
let lim: i64 = lim_v.as_i64().wrapping_sub((if rel == 2 {
1
} else {
0
}));
if lim < start_i || lim > I53_MAX.wrapping_sub(1) {
return u64::MAX;
}
let bp: u64 = cmp_pc.wrapping_add(2);
let b0: Instr = code[bp as usize];
let b1: Instr = code[bp.wrapping_add(1) as usize];
let mut kind: u8 = 0;
let mut ip: u64 = 0;
let mut dreg: u16 = 0;
if b0.op == OP_V2I && (b0.flags & 1) == 0 && b0.a == v_i && b0.dst != WIDE_OPERAND && b1.op == OP_LD_FLD_V && (b1.flags & 1) == 0 && b1.a == b0.dst && b1.dst != WIDE_OPERAND && b1.dst != v_i && b1.dst != cmp.b {
let b2: Instr = code[bp.wrapping_add(2) as usize];
if b2.op == OP_ARR_ADD && (b2.flags & 0x23) == (VM_ARR_GLOBAL | 0x20) && b2.a == b1.dst && b2.dst != WIDE_OPERAND && b2.b != WIDE_OPERAND {
kind = 1;
ip = bp.wrapping_add(3);
dreg = b2.b;
} else if bp.wrapping_add(7) < end && b2.op == OP_CALL_BUILTIN && (b2.flags & 0x80) != 0 && b2.a == b1.dst && b2.b == 1 && b2.dst != WIDE_OPERAND && b2.dst != v_i && b2.dst != cmp.b {
let bt: u8 = b2.flags & 0x7f;
let b3: Instr = code[bp.wrapping_add(3) as usize];
if (bt == VM_BUILTIN_TOLOWER || bt == VM_BUILTIN_TOUPPER) && b3.op == OP_ARR_ADD && (b3.flags & 0x23) == (VM_ARR_GLOBAL | 0x20) && b3.a == b2.dst && b3.dst != WIDE_OPERAND && b3.b != WIDE_OPERAND {
kind = if bt == VM_BUILTIN_TOLOWER {
2
} else {
3
};
ip = bp.wrapping_add(4);
dreg = b3.b;
}
} else if bp.wrapping_add(9) < end && b2.op == OP_LD_G && b2.flags == BANK_F && b2.dst != WIDE_OPERAND && b2.a != WIDE_OPERAND && b2.a as u64 != g_i {
let b3: Instr = code[bp.wrapping_add(3) as usize];
let b4: Instr = code[bp.wrapping_add(4) as usize];
let b5: Instr = code[bp.wrapping_add(5) as usize];
if b3.op == OP_V2F && b3.a == b1.dst && b3.dst != WIDE_OPERAND && b3.dst != b2.dst && b4.op == OP_ADD_F && b4.dst != WIDE_OPERAND && ((b4.a == b2.dst && b4.b == b3.dst) || (b4.a == b3.dst && b4.b == b2.dst)) && b5.op == OP_ST_G && (b5.flags & 0x0f) == BANK_F && b5.dst == b2.a && b5.a == b4.dst {
kind = 6;
ip = bp.wrapping_add(6);
dreg = b2.dst;
}
}
} else if b0.op == OP_ARR_LD && (b0.flags & 3) == VM_ARR_GLOBAL && b0.b == v_i && b0.a != WIDE_OPERAND && b0.dst != WIDE_OPERAND && b0.dst != v_i && (has_l || b0.dst != cmp.b) {
if b1.op == OP_ARR_ADD && (b1.flags & 0x23) == (VM_ARR_GLOBAL | 0x20) && b1.a == b0.dst && b1.dst != WIDE_OPERAND && b1.b != WIDE_OPERAND && b1.dst != b0.a {
kind = 4;
ip = bp.wrapping_add(2);
dreg = b1.b;
} else if bp.wrapping_add(7) < end && b1.op == OP_CALL_BUILTIN && (b1.flags & 0xff) == (VM_BUILTIN_LENGTH | 0x80) && b1.a == b0.dst && b1.b == 1 && b1.dst != WIDE_OPERAND && b1.dst != v_i && (has_l || b1.dst != cmp.b) {
let b2: Instr = code[bp.wrapping_add(2) as usize];
let b3: Instr = code[bp.wrapping_add(3) as usize];
if b2.op == OP_V2F && b2.a == b1.dst && b2.dst != WIDE_OPERAND && b3.op == OP_ARR_ADD && (b3.flags & 3) == VM_ARR_GLOBAL && b3.a == v_i && b3.b == b2.dst && b3.dst != WIDE_OPERAND && b3.dst != b0.a {
kind = 5;
ip = bp.wrapping_add(4);
dreg = b2.dst;
}
}
}
if kind == 0 || ip.wrapping_add(3) >= end {
return u64::MAX;
}
let i0: Instr = code[ip as usize];
let i1: Instr = code[ip.wrapping_add(1) as usize];
let i2: Instr = code[ip.wrapping_add(2) as usize];
let i3: Instr = code[ip.wrapping_add(3) as usize];
if i0.op != OP_V2F || i0.a != v_i || i0.dst == WIDE_OPERAND || i1.op != OP_ADD_F || i1.a != i0.dst || i1.b == WIDE_OPERAND || i1.b == i0.dst || i1.dst == WIDE_OPERAND || i1.dst == i1.b || i2.op != OP_ST_G || (i2.flags & 0x0f) != BANK_F || i2.dst as u64 != g_i || i2.a != i1.dst || i3.op != OP_JMP || decode_jump_target(i3.a, i3.b) as u64 != hdr_pc || vm.f_regs[f_base.wrapping_add(i1.b as u64) as usize] != 1.0 {
return u64::MAX;
}
if (kind <= 4 && (i0.dst == dreg || i1.dst == dreg)) || (kind == 5 && dreg == i1.b) || (kind == 6 && (dreg == i1.b || code[bp.wrapping_add(3) as usize].dst == i1.b || code[bp.wrapping_add(4) as usize].dst == i1.b)) {
return u64::MAX;
}
let mut cur: i64 = start_i;
let mut last_len: u64 = 0;
let mut prev_acc: f64 = 0.0;
let mut last_fv: f64 = 0.0;
let cs = &vm.prog.str_blob[..];
let sp = &vm.prog.str_spans[..];
let sip: SipKey = vm.sip_key;
if kind <= 3 || kind == 6 {
if vm.rec.is_owned || !vm.rec.split_done || vm.rec.mod_count != 0 || lim > MAX_FIELD_INDEX as i64 || lim as u64 > vm.rec.fields.len() as u64 {
return u64::MAX;
}
let r0 = &vm.reader.buf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let flds = &vm.rec.fields[..];
if kind == 6 {
let gid: u64 = code[bp.wrapping_add(2) as usize].a as u64;
let mut acc: f64 = vm.g_f[gid as usize];
while cur <= lim {
let fr: FieldRef = flds[cur.wrapping_sub(1) as u64 as usize];
prev_acc = acc;
last_fv = if fr.lo < fr.hi() && fr.hi() <= r0.len() as u64 {
parse_field_f64_fast(&r0[fr.lo as usize..fr.hi() as usize])
} else {
0.0
};
acc += last_fv;
cur = cur.wrapping_add(1);
}
vm.g_f[gid as usize] = acc;
if (code[bp.wrapping_add(5) as usize].flags & 0x20) != 0 {
vm.g_f_init[gid as usize] = 1;
}
vm.f_regs[f_base.wrapping_add(dreg as u64) as usize] = prev_acc;
vm.f_regs[f_base.wrapping_add(code[bp.wrapping_add(3) as usize].dst as u64) as usize] = last_fv;
vm.f_regs[f_base.wrapping_add(code[bp.wrapping_add(4) as usize].dst as u64) as usize] = acc;
} else if kind == 1 {
let cid: u64 = code[bp.wrapping_add(2) as usize].dst as u64;
let delta: f64 = vm.f_regs[f_base.wrapping_add(dreg as u64) as usize];
while cur <= lim {
let fr: FieldRef = flds[cur.wrapping_sub(1) as u64 as usize];
let sl: &[u8] = if fr.lo < fr.hi() && fr.hi() <= r0.len() as u64 {
&r0[fr.lo as usize..fr.hi() as usize]
} else {
b""
};
let ei: u64 = vm.globals_arr[cid as usize].ensure_entry_h(sl, 0, sip);
let _ = vm.globals_arr[cid as usize].add_num_at(&mut vm.str_pool, ei, delta, cs, sp);
cur = cur.wrapping_add(1);
}
} else {
let cid: u64 = code[bp.wrapping_add(3) as usize].dst as u64;
let delta: f64 = vm.f_regs[f_base.wrapping_add(dreg as u64) as usize];
let mut sbuf: [u8; 64] = [0u8; 64];
let lo_b: u8 = if kind == 2 {
65
} else {
97
};
let hi_b: u8 = lo_b.wrapping_add(25);
let is_single: bool = matches!(vm.enc, Encoding::Single);
while cur <= lim {
let fr: FieldRef = flds[cur.wrapping_sub(1) as u64 as usize];
let flen: u64 = if fr.lo < fr.hi() && fr.hi() <= r0.len() as u64 {
fr.hi().wrapping_sub(fr.lo)
} else {
0
};
if flen > 64 {
break;
}
let mut j: u64 = 0;
let mut or_b: u8 = 0;
while j < flen {
let c: u8 = r0[fr.lo.wrapping_add(j) as usize];
or_b = or_b | c;
sbuf[j as usize] = if c >= lo_b && c <= hi_b {
c ^ 32
} else {
c
};
j = j.wrapping_add(1);
}
if !is_single && (or_b & 0x80) != 0 {
break;
}
let ei: u64 = vm.globals_arr[cid as usize].ensure_entry_h(&sbuf[..flen as usize], 0, sip);
let _ = vm.globals_arr[cid as usize].add_num_at(&mut vm.str_pool, ei, delta, cs, sp);
cur = cur.wrapping_add(1);
}
}
} else if kind == 4 {
let aid: u64 = b0.a as u64;
let cid: u64 = b1.dst as u64;
if !vm.globals_arr[aid as usize].split_keys || lim as u64 > vm.globals_arr[aid as usize].entry_count || vm.globals_arr[aid as usize].key_pages.len() != 1 || vm.globals_arr[aid as usize].str_id_pages.len() != 1 {
return u64::MAX;
}
let delta: f64 = vm.f_regs[f_base.wrapping_add(dreg as u64) as usize];
while cur <= lim {
let idx: u64 = cur.wrapping_sub(1) as u64;
let t: u8 = vm.globals_arr[aid as usize].tag_pages[0][idx as usize];
if t != ARR_TAG_STR && t != ARR_TAG_STRNUM {
break;
}
let sid: StrId = vm.globals_arr[aid as usize].str_id_pages[0][idx as usize];
let ei: u64 = if sid.is_const() {
vm.globals_arr[cid as usize].ensure_entry_h(const_str_slice(cs, sp, sid), 0, sip)
} else {
vm.globals_arr[cid as usize].ensure_entry_h(vm.str_pool.dyn_slice(sid), 0, sip)
};
let _ = vm.globals_arr[cid as usize].add_num_at(&mut vm.str_pool, ei, delta, cs, sp);
cur = cur.wrapping_add(1);
}
} else {
let aid: u64 = b0.a as u64;
let cid: u64 = code[bp.wrapping_add(3) as usize].dst as u64;
if !matches!(vm.enc, Encoding::Single) || !vm.globals_arr[aid as usize].split_keys || !vm.globals_arr[cid as usize].split_keys || lim as u64 > vm.globals_arr[aid as usize].entry_count || lim as u64 > vm.globals_arr[cid as usize].entry_count || vm.globals_arr[aid as usize].key_pages.len() != 1 || vm.globals_arr[aid as usize].str_id_pages.len() != 1 || vm.globals_arr[cid as usize].key_pages.len() != 1 {
return u64::MAX;
}
while cur <= lim {
let idx: u64 = cur.wrapping_sub(1) as u64;
let t: u8 = vm.globals_arr[aid as usize].tag_pages[0][idx as usize];
if t != ARR_TAG_STR && t != ARR_TAG_STRNUM {
break;
}
let slen: u64 = vm.str_pool.len_of(sp, vm.globals_arr[aid as usize].str_id_pages[0][idx as usize]);
if !vm.globals_arr[cid as usize].add_int_at(idx, slen as i64) {
break;
}
last_len = slen;
cur = cur.wrapping_add(1);
}
}
if cur == start_i {
return u64::MAX;
}
vm.g_f[g_i as usize] = cur as f64;
if (i2.flags & 0x20) != 0 {
vm.g_f_init[g_i as usize] = 1;
}
if kind <= 3 || kind == 6 {
vm.i_regs[i_base.wrapping_add(b0.dst as u64) as usize] = cur.wrapping_sub(1);
if kind == 6 {
{ let abs = v_base.wrapping_add(b1.dst as u64); let new_val = Val::rec_span(cur.wrapping_sub(1) as u32, vm.rec.gen_); vm_set_vreg_rec_span(vm, abs, new_val) };
} else {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(b1.dst as u64), Val::uninit());
}
if kind == 2 || kind == 3 {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(code[bp.wrapping_add(2) as usize].dst as u64), Val::uninit());
}
} else {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(b0.dst as u64), Val::uninit());
if kind == 5 {
let b2: Instr = code[bp.wrapping_add(2) as usize];
vm_set_vreg_non_rec(vm, v_base.wrapping_add(b1.dst as u64), if (b2.flags & 0x80) != 0 {
Val::uninit()
} else {
Val::int(last_len as i64)
});
vm.f_regs[f_base.wrapping_add(b2.dst as u64) as usize] = last_len as f64;
}
}
vm.f_regs[f_base.wrapping_add(i0.dst as u64) as usize] = cur.wrapping_sub(1) as f64;
vm.f_regs[f_base.wrapping_add(i1.dst as u64) as usize] = cur as f64;
if cur > lim {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(v_i as u64), Val::int(cur));
if has_l {
vm_set_vreg_non_rec(vm, v_base.wrapping_add(h1.dst as u64), lim_v);
}
vm.i_regs[i_base.wrapping_add(cmp.dst as u64) as usize] = 0;
decode_jump_target(jmpf.a, jmpf.b) as u64
} else {
vm.i_regs[i_base.wrapping_add(cmp.dst as u64) as usize] = 1;
hdr_pc
}
}

pub(crate) fn vm_op_builtin_slow(vm: &mut Vm, d_abs: u64, a: u32, b: u32, flags: u8, v_base: u64, slot_base: u64) -> bool {
match 'try_9: {
let bf: BuiltinFn = match BuiltinFn::from_u8_tag(flags) {
Some(f) => f,
None => break 'try_9 Err(RuntimeError { msg: Str::lit("invalid builtin function tag"), safe: false }),
};
let res: Val = match vm_exec_builtin(vm, bf, a, b, v_base, slot_base) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
vm_set_vreg(vm, d_abs, res);
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(always)]
pub(crate) fn vm_next_batch_record(vm: &mut Vm, rs_byte: u8) -> bool {
if vm.live_rec_spans > 0 {
vm_discard_dead_rec_spans(vm);
}
if vm.streams.stdout.epipe_hit || vm.fs_dirty || vm.rs.len() != 1 || (&vm.rs)[0] != rs_byte || matches!(vm.reader.src, ReaderSource::Closed) || !vm_fs_snap_eq(vm.rec.saved_fs, vm.fs_snap) {
return false;
}
match take_delimited_for(&mut vm.reader, rs_byte, false) {
Some((lo, hi)) => {
{ let fs_snap = vm.fs_snap; accept_borrowed_record_fast(&mut vm.rec, &mut vm.str_pool, lo, hi, fs_snap) };
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
if (vm.ov_mask & 7) != 0 {
vm_clear_rec_ovs(vm);
}
true
},
None => false,
}
}

/// Scans a batched main rule once before execution to find:
/// - `eager_k`: highest constant field index `1..=128` unconditionally read in the entry block
///   (before any jump, call, or record mutation) so the first field access splits up to it in one pass.
/// - `only_k`: the sole constant field index `> 0` read anywhere in the rule when no other field,
///   `NF`, call, backward jump, or record-clobbering op occurs (enabling zero-push direct `find_nth_field_*`
///   without rescanning a record on every loop iteration).
pub(crate) fn vm_analyze_main_fields(code: &[Instr], entry: u64, end: u64) -> (u32, u32) {
let mut in_entry_bb: bool = true;
let mut eager_k: u32 = 0;
let mut only_ok: bool = true;
let mut no_fld: bool = true;
let mut only_k: u32 = 0;
let mut i: u64 = entry;
while i < end {
let ins: Instr = code[i as usize];
let op: u8 = ins.op;
if op == OP_LD_FLD_V || op == OP_LD_FLD_NUM {
if (ins.flags & 1) != 0 && ins.a != WIDE_OPERAND {
let k: u32 = ins.a as u32;
if k != 0 {
no_fld = false;
if in_entry_bb && k > eager_k && k <= 128 {
eager_k = k;
}
if only_k == 0 {
only_k = k;
} else if only_k != k {
only_ok = false;
}
}
} else {
only_ok = false;
no_fld = false;
}
} else if op == OP_CMP_FIELD_NUM {
if (ins.flags & 0x10) != 0 && ins.a != WIDE_OPERAND && ins.a > 0 {
let k: u32 = ins.a as u32;
no_fld = false;
if in_entry_bb && k > eager_k && k <= 128 {
eager_k = k;
}
if only_k == 0 {
only_k = k;
} else if only_k != k {
only_ok = false;
}
} else if (ins.flags & 0x10) == 0 || ins.a != 0 {
only_ok = false;
no_fld = false;
}
} else if op == OP_JMP || op == OP_JMP_TRUE || op == OP_JMP_FALSE {
in_entry_bb = false;
let tgt: i32 = decode_jump_target(ins.a, ins.b);
if tgt < 0 || (tgt as u64) <= i {
only_ok = false;
}
} else if op == OP_ENTER_NUM_LOOP {
in_entry_bb = false;
if ins.a == WIDE_OPERAND || (ins.a as u64) <= i {
only_ok = false;
}
} else if op == OP_NEXT_REC || op == OP_NEXT_FILE || op == OP_EXIT_PROG {
in_entry_bb = false;
} else if op == OP_CALL_FN || op == OP_ST_FLD || op == OP_INC_FLD || op == OP_SUB_OP || op == OP_GETLINE || op == OP_ST_SPEC || op == OP_LD_SPEC {
in_entry_bb = false;
if op != OP_LD_SPEC {
only_ok = false;
no_fld = false;
} else if ins.a as u32 == VM_SPEC_NF {
only_ok = false;
}
}
i += 1;
}
(eager_k, if only_ok && only_k > 0 {
only_k
} else if no_fld {
u32::MAX
} else {
0
})
}

#[inline(always)]
pub(crate) fn vm_find_only_field(fs_snap: FsSnap, r0: &[u8], k: u32) -> (u64, u64) {
match fs_snap {
FsSnap::DefaultSpace => find_nth_field_ws(r0, k as u64),
FsSnap::SingleByte(sep) => find_nth_field_byte(r0, sep, k as u64),
_ => (u64::MAX, u64::MAX),
}
}

pub(crate) fn vm_count_fields_fast(r0: &[u8], fs_snap: FsSnap) -> i64 {
let n: u64 = r0.len() as u64;
if n == 0 {
return 0;
}
match fs_snap {
FsSnap::SingleByte(sep) => 1u64.wrapping_add(vm_count_byte_in(r0, 0, n, sep)) as i64,
FsSnap::DefaultSpace => {
let mut cnt: u64 = 0;
let mut at: u64 = 0;
let mut prev: u64 = 0;
while at.wrapping_add(64) <= n {
let non: u64 = rt::bytes::mask64_3(r0, at, b' ', b'\t', b'\n') ^ 0xffff_ffff_ffff_ffff;
cnt = cnt.wrapping_add((non & (((non << 1) | prev) ^ 0xffff_ffff_ffff_ffff)).count_ones() as u64);
prev = non >> 63;
at = at.wrapping_add(64);
}
while at < n {
let b: u8 = r0[at as usize];
let is_n: u64 = if b != b' ' && b != b'\t' && b != b'\n' {
1
} else {
0
};
if is_n == 1 && prev == 0 {
cnt = cnt.wrapping_add(1);
}
prev = is_n;
at = at.wrapping_add(1);
}
cnt as i64
},
_ => -1,
}
}

pub(crate) fn vm_ldfld_only_fused(vm: &mut Vm, code: &[Instr], pc: u64, end: u64, dst_r: u16, d_abs: u64, k: u32, f_base: u64, v_base: u64) -> u64 {
let r0 = &(&*vm.reader.buf)[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let n0: Instr = code[pc as usize];
if pc.wrapping_add(1) < end && n0.op == OP_CONST_F && n0.dst != WIDE_OPERAND && n0.a != WIDE_OPERAND {
let n1: Instr = code[pc.wrapping_add(1) as usize];
if n1.op == OP_ARR_ADD && (n1.flags & 0x23) == (VM_ARR_GLOBAL | 0x20) && n1.a == dst_r && n1.b == n0.dst && n1.dst != WIDE_OPERAND {
let (flo, fhi) = vm_find_only_field(vm.rec.saved_fs, r0, k);
if flo == u64::MAX {
return 0;
}
let delta: f64 = vm.prog.f_consts[n0.a as u64 as usize];
vm.f_regs[f_base.wrapping_add(n0.dst as u64) as usize] = delta;
let _ = { let _ = &vm.globals_arr[n1.dst as u64 as usize]; let key = if flo < fhi {
&r0[flo as usize..fhi as usize]
} else {
b""
}; let sip = vm.sip_key; vm.globals_arr[n1.dst as u64 as usize].ensure_add_num_h(&mut vm.str_pool, key, 0, sip, delta, &vm.prog.str_blob, &vm.prog.str_spans) };
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
return pc.wrapping_add(2);
}
} else if n0.op == OP_CALL_BUILTIN && n0.a == dst_r && n0.b == 1 && n0.dst != WIDE_OPERAND {
let (flo, fhi) = vm_find_only_field(vm.rec.saved_fs, r0, k);
if flo == u64::MAX {
return 0;
}
let slen: u64 = if flo < fhi {
utf_char_len(&r0[flo as usize..fhi as usize], vm.enc)
} else {
0
};
let nd: u64 = v_base.wrapping_add(n0.dst as u64);
if nd != d_abs {
vm_set_vreg_non_rec(vm, d_abs, Val::uninit());
}
vm_set_vreg_non_rec(vm, nd, Val::int(slen as i64));
return pc.wrapping_add(1);
}
0
}
