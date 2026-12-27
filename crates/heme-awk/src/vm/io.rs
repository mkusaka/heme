//! `apps/bawk2/vm/io.blood`.
use crate::*;

#[inline(never)]
pub(crate) fn vm_op_print_rec_queue(vm: &mut Vm, lo: u64, rlen: u64) -> u8 {
let ok: bool = match 'try_1: {
match { let reader_id = vm.reader.id; let buf_gen = vm.reader.buf_gen; vm.streams.queue_borrowed_stdout(reader_id, buf_gen, lo, rlen, &*vm.reader.buf) } { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
if !ok {
return 2;
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[inline(never)]
pub(crate) fn vm_op_print_rec_slow(vm: &mut Vm, pc32: u32, dst_raw: u16, flags: u8, v_base: u64) -> u8 {
let redir_tag: u8 = flags & 0x0f;
if redir_tag != 0 && vm.safe_mode {
let _ = vm_set_err(vm, RuntimeError { msg: Str::lit("output redirection is forbidden in safe mode"), safe: true });
return 2;
}
let use_rv: bool = matches!(vm.rec.rec0_val, Some(_));
if let Some(rv) = vm.rec.rec0_val {
vm.scratch_b.clear();
{ let enc = vm.enc; write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut vm.scratch_b, &vm.ofmt, enc) };
} else {
vm_ensure_rec0_ready(vm);
}
if redir_tag == 0 {
if !vm.streams.stdout.epipe_hit {
let ok: bool = match 'try_2: {
let rbuf = &vm.reader.buf[..];
let ors_v = &vm.ors[..];
if !use_rv && !vm.rec.is_owned && ors_v.len() == 1 && vm.rec.borrow_hi < rbuf.len() as u64 && rbuf[vm.rec.borrow_hi as usize] == ors_v[0] {
match { let reader_id = vm.reader.id; let buf_gen = vm.reader.buf_gen; let lo = vm.rec.borrow_lo; let len = (vm.rec.borrow_hi - vm.rec.borrow_lo) + 1; vm.streams.queue_borrowed_stdout(reader_id, buf_gen, lo, len, rbuf) } { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
} else {
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
} else if vm.streams.stdout.slab_len > 0 {
vm.streams.stdout.drain_slab();
}
let piece = if use_rv {
&vm.scratch_b[..]
} else if vm.rec.is_owned {
&vm.rec.owned_rec[..]
} else {
&rbuf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize]
};
if (piece.len() as u64 + ors_v.len() as u64) < OUT_BUF_CAP {
rt::push_bytes(&mut vm.streams.stdout.buf, piece);
if ors_v.len() == 1 {
rt::push_byte(&mut vm.streams.stdout.buf, ors_v[0]);
} else if !ors_v.is_empty() {
rt::push_bytes(&mut vm.streams.stdout.buf, ors_v);
}
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
match vm.streams.flush_stdout() { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
}
} else {
match vm.streams.write_stdout_bytes(piece, rbuf) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
match vm.streams.write_stdout_bytes(ors_v, rbuf) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
}
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
if !ok {
return 2;
}
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
return 0;
}
let redir: RedirKind = match RedirKind::from_u8_tag(redir_tag) {
Some(r) => r,
None => RedirKind::None,
};
let d: u64 = vm_rw(&vm.prog, pc32, 0, dst_raw) as u64;
let mut tb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[(v_base + d) as usize]; vm_val_to_bytes_into(vm, v, &mut tb) };
if !use_rv {
vm.scratch_b.clear();
rt::push_bytes(&mut vm.scratch_b, vm_rec0_slice(&vm.rec, &*vm.reader.buf));
}
rt::push_bytes(&mut vm.scratch_b, &vm.ors);
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
}
let ok: bool = match 'try_3: {
match vm.streams.write_redir(redir, &tb, &vm.scratch_b) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
let _ = std::mem::replace(&mut vm.scratch_a, tb);
if !ok {
return 2;
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[cold]
pub(crate) fn vm_flush_stdout_checked(vm: &mut Vm) -> u8 {
let ok: bool = match 'try_4: {
match vm.streams.flush_stdout() { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
if !ok {
return 2;
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[cold]
pub(crate) fn vm_op_print_args_redir(vm: &mut Vm, pc32: u32, dst_raw: u16, base_rel: u64, argc: u64, redir_tag: u8, v_base: u64) -> u8 {
if vm.safe_mode {
let _ = vm_set_err(vm, RuntimeError { msg: Str::lit("output redirection is forbidden in safe mode"), safe: true });
return 2;
}
let redir: RedirKind = match RedirKind::from_u8_tag(redir_tag) {
Some(r) => r,
None => RedirKind::None,
};
let d: u64 = vm_rw(&vm.prog, pc32, 0, dst_raw) as u64;
let mut tb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[(v_base + d) as usize]; vm_val_to_bytes_into(vm, v, &mut tb) };
let mut ob: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
ob.clear();
for k in 0..argc {
if k > 0 && !vm.ofs.is_empty() {
rt::push_bytes(&mut ob, &vm.ofs);
}
let v: Val = vm.v_regs[(v_base + base_rel + k) as usize];
vm_append_val_into(vm, v, true, &mut ob);
}
if !vm.ors.is_empty() {
rt::push_bytes(&mut ob, &vm.ors);
}
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
}
let ok: bool = match 'try_6: {
match vm.streams.write_redir(redir, &tb, &ob) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
let _ = std::mem::replace(&mut vm.scratch_a, tb);
let _ = std::mem::replace(&mut vm.scratch_b, ob);
if !ok {
return 2;
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[inline(always)]
pub(crate) fn vm_fld_short_slice<'a>(rec: &'a RecordState, r0: &'a [u8], pool: &'a StrPool, cs: &'a [u8], sp: &'a [ByteSpan], k: u32) -> (bool, &'a [u8]) {
let idx: u64 = (k - 1) as u64;
if idx >= rec.fields.len() as u64 {
return (true, &r0[..0]);
}
let f: FieldRef = rec.fields[idx as usize];
if !f.is_modified() {
let s = if f.lo < f.hi() && f.hi() <= r0.len() as u64 {
&r0[f.lo as usize..f.hi() as usize]
} else {
&r0[..0]
};
return (s.len() <= 32, s);
}
let mv: Val = rec.mod_fields[f.mod_idx() as u64 as usize];
if mv.is_uninit() {
return (true, &r0[..0]);
}
if mv.has_str_id() {
let sid: StrId = mv.str_id();
let s = if sid.is_const() {
const_str_slice(cs, sp, sid)
} else {
pool.dyn_slice(sid)
};
return (s.len() <= 32, s);
}
(false, &r0[..0])
}

#[cold]
pub(crate) fn vm_slab_prepare(vm: &mut Vm, rbuf: &[u8], need: u64) -> u8 {
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
}
if vm.streams.stdout.slab_len > 0 || vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
let st: u8 = vm_flush_stdout_checked(vm);
if st != 0 {
return st;
}
}
vm.streams.stdout.grow_slab(need);
0
}

#[cold]
pub(crate) fn vm_print_long_1(vm: &mut Vm, rbuf: &[u8], s0: &[u8], ors_b: u8) -> u8 {
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
} else if vm.streams.stdout.slab_len > 0 {
vm.streams.stdout.drain_slab();
}
if !s0.is_empty() {
rt::push_bytes(&mut vm.streams.stdout.buf, s0);
}
rt::push_byte(&mut vm.streams.stdout.buf, ors_b);
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
return vm_flush_stdout_checked(vm);
}
0
}

#[cold]
pub(crate) fn vm_print_long_2(vm: &mut Vm, rbuf: &[u8], s0: &[u8], ofs_b: u8, s1: &[u8], ors_b: u8) -> u8 {
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
} else if vm.streams.stdout.slab_len > 0 {
vm.streams.stdout.drain_slab();
}
if !s0.is_empty() {
rt::push_bytes(&mut vm.streams.stdout.buf, s0);
}
rt::push_byte(&mut vm.streams.stdout.buf, ofs_b);
if !s1.is_empty() {
rt::push_bytes(&mut vm.streams.stdout.buf, s1);
}
rt::push_byte(&mut vm.streams.stdout.buf, ors_b);
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
return vm_flush_stdout_checked(vm);
}
0
}

#[inline(always)]
pub(crate) fn vm_print_2_recspan(vm: &mut Vm, rbuf: &[u8], k0: u32, k1: u32, ofs_b: u8, ors0: u8, has_ors1: bool, ors1: u8, cap_fmt: bool) -> u8 {
{ let idx = if k0 > k1 {
k0
} else {
k1
}; let enc = vm.enc; vm.rec.ensure_field(idx, rbuf, &mut vm.re_cache, enc) };
let nf: u64 = vm.rec.fields.len() as u64;
let i0: u64 = (k0 - 1) as u64;
let i1: u64 = (k1 - 1) as u64;
if vm.rec.is_owned || (i0 < nf && vm.rec.fields[i0 as usize].is_modified()) || (i1 < nf && vm.rec.fields[i1 as usize].is_modified()) {
return 3;
}
let blo: u64 = vm.rec.borrow_lo;
let rlen: u64 = vm.rec.borrow_hi - blo;
let mut o0: u64 = 0;
let mut l0: u64 = 0;
let mut o1: u64 = 0;
let mut l1: u64 = 0;
if i0 < nf {
let f0: FieldRef = vm.rec.fields[i0 as usize];
if f0.lo < f0.hi() && f0.hi() <= rlen {
o0 = f0.lo;
l0 = f0.hi() - f0.lo;
}
}
if i1 < nf {
let f1: FieldRef = vm.rec.fields[i1 as usize];
if f1.lo < f1.hi() && f1.hi() <= rlen {
o1 = f1.lo;
l1 = f1.hi() - f1.lo;
}
}
if l0 <= 32 && l1 <= 32 {
let mut ok: bool = vm.streams.stdout.pending_len == 0 && vm.streams.stdout.try_slab_2(rbuf, blo + o0, l0, ofs_b, blo + o1, l1, ors0);
if !ok {
let st: u8 = vm_slab_prepare(vm, rbuf, 96);
if st != 0 {
return st;
}
ok = vm.streams.stdout.try_slab_2(rbuf, blo + o0, l0, ofs_b, blo + o1, l1, ors0);
}
if ok {
if !has_ors1 || vm.streams.stdout.try_slab_1(rbuf, 0, 0, ors1) {
return 0;
}
let st: u8 = vm_slab_prepare(vm, rbuf, 64);
if st != 0 {
return st;
}
if vm.streams.stdout.try_slab_1(rbuf, 0, 0, ors1) {
return 0;
}
return vm_print_long_1(vm, rbuf, b"", ors1);
}
}
if !has_ors1 {
if cap_fmt {
let cur: u64 = vm.streams.stdout.buf.len() as u64 + vm.streams.stdout.pending_len + vm.streams.stdout.slab_len;
if l0 > MAX_STR_BYTES || l1 > MAX_STR_BYTES - l0 || 2 > MAX_STR_BYTES - l0 - l1 || cur > MAX_STR_BYTES - l0 - l1 - 2 {
return 3;
}
}
return vm_print_long_2(vm, rbuf, if l0 > 0 {
&rbuf[(blo + o0) as usize..(blo + o0 + l0) as usize]
} else {
b""
}, ofs_b, if l1 > 0 {
&rbuf[(blo + o1) as usize..(blo + o1 + l1) as usize]
} else {
b""
}, ors0);
}
3
}

#[inline(never)]
pub(crate) fn vm_op_print_args(vm: &mut Vm, pc32: u32, dst_raw: u16, base_rel: u64, argc: u64, flags: u8, v_base: u64) -> u8 {
let redir_tag: u8 = flags & 0x0f;
if redir_tag != 0 {
return vm_op_print_args_redir(vm, pc32, dst_raw, base_rel, argc, redir_tag, v_base);
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
let base: u64 = v_base + base_rel;
if argc == 1 {
let mut v0: Val = vm.v_regs[base as usize];
if v0.is_rec_span() {
let k0: u32 = v0.id;
let ors_v = &vm.ors[..];
if k0 == 0 && !vm.rec.rec0_dirty && !vm.rec.is_owned && ors_v.len() == 1 {
let hi: u64 = vm.rec.borrow_hi;
if hi < rbuf.len() as u64 && rbuf[hi as usize] == ors_v[0] {
let lo: u64 = vm.rec.borrow_lo;
let rlen: u64 = (hi - lo) + 1;
let plen: u64 = vm.streams.stdout.pending_len;
if plen > 0 && vm.streams.stdout.pending_reader_id == vm.reader.id && vm.streams.stdout.pending_buf_gen == vm.reader.buf_gen && vm.streams.stdout.pending_lo + plen == lo && vm.streams.stdout.buf.len() as u64 + plen + rlen < OUT_BUF_CAP {
vm.streams.stdout.pending_len = plen + rlen;
return 0;
}
return vm_op_print_rec_queue(vm, lo, rlen);
}
}
if k0 > 0 && ors_v.len() == 1 {
let ors_b: u8 = ors_v[0];
{ let enc = vm.enc; vm.rec.ensure_field(k0, rbuf, &mut vm.re_cache, enc) };
let fidx: u64 = (k0 - 1) as u64;
if fidx < vm.rec.fields.len() as u64 {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
if !vm.rec.is_owned {
let blo: u64 = vm.rec.borrow_lo;
let rlen: u64 = vm.rec.borrow_hi - blo;
let flen: u64 = if lo < hi && hi <= rlen {
hi - lo
} else {
0
};
if flen <= 32 {
if vm.streams.stdout.pending_len == 0 && vm.streams.stdout.try_slab_1(rbuf, blo + lo, flen, ors_b) {
return 0;
}
let st: u8 = vm_slab_prepare(vm, rbuf, 64);
if st != 0 {
return st;
}
if vm.streams.stdout.try_slab_1(rbuf, blo + lo, flen, ors_b) {
return 0;
}
}
let s0: &[u8] = if flen > 0 {
&rbuf[(blo + lo) as usize..(blo + hi) as usize]
} else {
b""
};
return vm_print_long_1(vm, rbuf, s0, ors_b);
}
let held_2 = std::rc::Rc::clone(&vm.rec.owned_rec);
let r0 = &held_2[..];
let s0: &[u8] = if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
};
return vm_print_long_1(vm, rbuf, s0, ors_b);
}
v0 = vm.rec.mod_fields[fr.mod_idx() as u64 as usize];
} else {
if vm.streams.stdout.pending_len == 0 && vm.streams.stdout.try_slab_1(rbuf, 0, 0, ors_b) {
return 0;
}
return vm_print_long_1(vm, rbuf, b"", ors_b);
}
}
}
if v0.has_str_id() && vm.ors.len() == 1 {
let sid: StrId = v0.str_id();
let ors_b: u8 = (&vm.ors)[0];
let slen: u64 = vm.str_pool.len_of(&vm.prog.str_spans, sid);
if slen <= 32 {
if vm.streams.stdout.pending_len == 0 {
let sl = if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
};
if vm.streams.stdout.try_slab_1(sl, 0, slen, ors_b) {
return 0;
}
}
let st: u8 = vm_slab_prepare(vm, rbuf, 64);
if st != 0 {
return st;
}
let sl2 = if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
};
if vm.streams.stdout.try_slab_1(sl2, 0, slen, ors_b) {
return 0;
}
}
}
} else if argc == 2 && vm.ofs.len() == 1 && (vm.ors.len() == 1 || vm.ors.len() == 2) {
let v0: Val = vm.v_regs[base as usize];
let v1: Val = vm.v_regs[(base + 1) as usize];
let ofs_b: u8 = (&vm.ofs)[0];
let ors_len: u64 = vm.ors.len() as u64;
let ors_b: u8 = (&vm.ors)[0];
if v0.is_rec_span() && v1.is_rec_span() && v0.id > 0 && v1.id > 0 {
let st2: u8 = { let has_ors1 = ors_len == 2; let ors1 = if ors_len == 2 {
(&vm.ors)[1]
} else {
0
}; vm_print_2_recspan(vm, rbuf, v0.id, v1.id, ofs_b, ors_b, has_ors1, ors1, false) };
if st2 != 3 {
return st2;
}
} else if ors_len == 1 && v0.is_int() && v1.is_int() {
let mut b0: [u8; 24] = [0u8; 24];
let mut b1: [u8; 24] = [0u8; 24];
let s0: u64 = fmt_i64_stack(v0.as_i64(), &mut b0);
let s1: u64 = fmt_i64_stack(v1.as_i64(), &mut b1);
let l0: u64 = 24 - s0;
let l1: u64 = 24 - s1;
if l0 + l1 + 1 <= 32 {
let mut tmp: [u8; 32] = [0u8; 32];
for i in 0..l0 {
tmp[i as usize] = b0[(s0 + i) as usize];
}
tmp[l0 as usize] = ofs_b;
for i in 0..l1 {
tmp[(l0 + 1 + i) as usize] = b1[(s1 + i) as usize];
}
let tot: u64 = l0 + l1 + 1;
if vm.streams.stdout.pending_len == 0 && vm.streams.stdout.try_slab_1(&tmp, 0, tot, ors_b) {
return 0;
}
let st: u8 = vm_slab_prepare(vm, rbuf, 64);
if st != 0 {
return st;
}
if vm.streams.stdout.try_slab_1(&tmp, 0, tot, ors_b) {
return 0;
}
}
}
}
if argc == 3 && vm.ofs.len() == 1 && vm.ors.len() == 1 && !vm.rec.is_owned {
let v0: Val = vm.v_regs[base as usize];
let v1: Val = vm.v_regs[(base + 1) as usize];
let v2: Val = vm.v_regs[(base + 2) as usize];
if v0.is_rec_span() && v1.is_rec_span() && v2.is_rec_span() && v0.id > 0 && v1.id > 0 && v2.id > 0 {
let mut kmax: u32 = if v0.id > v1.id {
v0.id
} else {
v1.id
};
if v2.id > kmax {
kmax = v2.id;
}
{ let enc = vm.enc; vm.rec.ensure_field(kmax, rbuf, &mut vm.re_cache, enc) };
let slen: u64 = vm.streams.stdout.slab.len() as u64;
if vm.streams.stdout.pending_len != 0 || slen < 128 || vm.streams.stdout.slab_len > slen - 128 {
let st: u8 = vm_slab_prepare(vm, rbuf, 128);
if st != 0 {
return st;
}
}
let r0 = &rbuf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize];
let cs = &vm.prog.str_blob[..];
let sp = &vm.prog.str_spans[..];
let (ok0, s0) = vm_fld_short_slice(&vm.rec, r0, &vm.str_pool, cs, sp, v0.id);
let (ok1, s1) = if ok0 {
vm_fld_short_slice(&vm.rec, r0, &vm.str_pool, cs, sp, v1.id)
} else {
(false, &r0[..0])
};
let (ok2, s2) = if ok1 {
vm_fld_short_slice(&vm.rec, r0, &vm.str_pool, cs, sp, v2.id)
} else {
(false, &r0[..0])
};
if ok2 && { let ofs = (&vm.ofs)[0]; let ors = (&vm.ors)[0]; vm.streams.stdout.try_slab_3_slices(s0, s1, s2, ofs, ors) } {
return 0;
}
}
}
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
} else if vm.streams.stdout.slab_len > 0 {
vm.streams.stdout.drain_slab();
}
let mut ob: Bytes = std::mem::replace(&mut vm.streams.stdout.buf, Bytes::new());
for k in 0..argc {
if k > 0 && !vm.ofs.is_empty() {
rt::push_bytes(&mut ob, &vm.ofs);
}
let v: Val = vm.v_regs[(base + k) as usize];
vm_append_val_into(vm, v, true, &mut ob);
}
if !vm.ors.is_empty() {
rt::push_bytes(&mut ob, &vm.ors);
}
let _ = std::mem::replace(&mut vm.streams.stdout.buf, ob);
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
return vm_flush_stdout_checked(vm);
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[cold]
pub(crate) fn vm_op_print_fmt_redir(vm: &mut Vm, d: u32, base_rel: u32, argc: u64, redir_tag: u8, emit_ors: bool, is_const: bool, v_base: u64) -> u8 {
if vm.safe_mode {
let _ = vm_set_err(vm, RuntimeError { msg: Str::lit("output redirection is forbidden in safe mode"), safe: true });
return 2;
}
let redir: RedirKind = match RedirKind::from_u8_tag(redir_tag) {
Some(r) => r,
None => RedirKind::None,
};
let mut ob: Bytes = std::mem::replace(&mut vm.scratch_b, Bytes::new());
ob.clear();
let ok: bool = match 'try_10: {
match vm_render_fmt_into(vm, is_const, d, v_base, base_rel, argc, &mut ob) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
if emit_ors && !vm.ors.is_empty() {
rt::push_bytes(&mut ob, &vm.ors);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
if !ok {
let _ = std::mem::replace(&mut vm.scratch_b, ob);
return 2;
}
let mut tb: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
{ let v = vm.v_regs[(v_base + base_rel as u64 + argc) as usize]; vm_val_to_bytes_into(vm, v, &mut tb) };
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
}
let wok: bool = match 'try_11: {
match vm.streams.write_redir(redir, &tb, &ob) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
let _ = std::mem::replace(&mut vm.scratch_a, tb);
let _ = std::mem::replace(&mut vm.scratch_b, ob);
if !wok {
return 2;
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[inline(never)]
pub(crate) fn vm_op_print_fmt(vm: &mut Vm, d: u32, base_rel: u32, argc: u64, flags: u8, v_base: u64) -> u8 {
let redir_tag: u8 = flags & 0x0f;
let emit_ors: bool = (flags & 0x10) != 0;
let is_const: bool = (flags & 0x20) != 0;
if redir_tag != 0 {
return vm_op_print_fmt_redir(vm, d, base_rel, argc, redir_tag, emit_ors, is_const, v_base);
}
if is_const && !emit_ors && argc == 2 && !vm.streams.stdout.epipe_hit && !vm.rec.is_owned {
let base: u64 = v_base + base_rel as u64;
let v0: Val = vm.v_regs[base as usize];
let v1: Val = vm.v_regs[(base + 1) as usize];
let pidx: u64 = d as u64;
if v0.is_rec_span() && v1.is_rec_span() && v0.id > 0 && v1.id > 0 && v0.rec_gen() == vm.rec.gen_ && v1.rec_gen() == vm.rec.gen_ && vm.prog.fmt_plans[pidx as usize].parts.len() == 4 && let FmtPart::Spec(s0) = vm.prog.fmt_plans[pidx as usize].parts[0] && let FmtPart::Lit { off: o1, len: l1 } = vm.prog.fmt_plans[pidx as usize].parts[1] && let FmtPart::Spec(s1) = vm.prog.fmt_plans[pidx as usize].parts[2] && let FmtPart::Lit { off: o2, len: l2 } = vm.prog.fmt_plans[pidx as usize].parts[3] && l1 == 1 && l2 == 1 && matches!(s0.conv, FmtConv::Str) && matches!(s1.conv, FmtConv::Str) && matches!(s0.width, FmtDim::None) && matches!(s0.prec, FmtDim::None) && matches!(s1.width, FmtDim::None) && matches!(s1.prec, FmtDim::None) {
let raw = &vm.prog.fmt_plans[pidx as usize].raw;
let st2: u8 = { let ofs_b = raw[o1 as u64 as usize]; let ors0 = raw[o2 as u64 as usize]; { let held_1 = std::rc::Rc::clone(&vm.reader.buf); vm_print_2_recspan(vm, &*held_1, v0.id, v1.id, ofs_b, ors0, false, 0, true) } };
if st2 != 3 {
return st2;
}
}
}
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
} else if vm.streams.stdout.slab_len > 0 {
vm.streams.stdout.drain_slab();
}
let mut ob: Bytes = std::mem::replace(&mut vm.streams.stdout.buf, Bytes::new());
let ok: bool = match 'try_12: {
match vm_render_fmt_into(vm, is_const, d, v_base, base_rel, argc, &mut ob) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
if emit_ors && !vm.ors.is_empty() {
rt::push_bytes(&mut ob, &vm.ors);
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), };
let _ = std::mem::replace(&mut vm.streams.stdout.buf, ob);
if !ok {
return 2;
}
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
return vm_flush_stdout_checked(vm);
}
if vm.streams.stdout.epipe_hit {
vm_unwind_if_needed(vm);
return 1;
}
0
}

#[inline]
pub(crate) fn vm_store_strnum_inplace_fast(pool: &mut StrPool, slot: &mut Val, data: &[u8]) -> bool {
if data.is_empty() {
replace_slot(pool, slot, Val::str_val(STR_EMPTY));
return true;
}
if slot.has_str_id() && slot.str_id().is_dyn() {
let oid: StrId = slot.str_id();
let idx: u64 = oid.index();
if pool.refs[idx as usize] == 1 {
let cap: u64 = pool.bufs[idx as usize].bytes.capacity() as u64;
if cap >= data.len() as u64 && cap <= STR_POOL_MAX_REUSE_CAP {
pool.bufs[idx as usize].bytes.clear();
rt::push_bytes(&mut pool.bufs[idx as usize].bytes, data);
pool.hashes[idx as usize] = 0;
let b0: u8 = data[0];
if (b0 >= b'0' && b0 <= b'9') || b0 == b'-' || b0 == b'+' || b0 == b'.' || b0 <= b' ' || (b0 | 32) == b'i' || (b0 | 32) == b'n' {
let (is_sn, bits) = parse_strnum_bits(data);
*slot = if is_sn {
Val::strnum(oid, f64::from_bits(bits))
} else {
Val::str_val(oid)
};
} else if slot.is_strnum() {
*slot = Val::str_val(oid);
}
return true;
}
}
}
false
}

pub(crate) fn vm_store_gl_global_slow(vm: &mut Vm, gidx: u64, in_idx: u64, lo: u64, hi: u64) -> bool {
match 'try_13: {
if in_idx == u64::MAX {
match vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[gidx as usize], &vm.reader.buf[lo as usize..hi as usize]) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
} else {
match vm_store_strnum_bytes_into_slot(&mut vm.str_pool, &mut vm.g_v[gidx as usize], &vm.streams.in_streams[in_idx as usize].reader.buf[lo as usize..hi as usize]) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
}
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

pub(crate) fn vm_op_getline_slow(vm: &mut Vm, d_abs: u64, aux_off: u64, flags: u8, i_base: u64, v_base: u64, slot_base: u64) -> bool {
match 'try_14: {
let mode: GetlineMode = match GetlineMode::from_u8_tag(flags) {
Some(m) => m,
None => GetlineMode::Plain,
};
vm.i_regs[d_abs as usize] = match vm_exec_getline(vm, mode, aux_off, i_base, v_base, slot_base) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(e) => vm_set_err(vm, e), }
}

#[inline(never)]
pub(crate) fn vm_op_getline(vm: &mut Vm, d_abs: u64, aux_off: u64, flags: u8, i_base: u64, v_base: u64, slot_base: u64) -> bool {
if vm.rs.len() == 1 {
let sep: u8 = (&vm.rs)[0];
if flags == VM_GL_INTO_VAR && !matches!(vm.reader.src, ReaderSource::Closed) && vm.prog.aux[aux_off as usize] == VM_TGT_GLOBAL_V {
if let Some((lo, hi)) = take_delimited_for(&mut vm.reader, sep, false) {
let gidx: u64 = vm.prog.aux[(aux_off + 1) as usize] as u64;
if !vm_store_strnum_inplace_fast(&mut vm.str_pool, &mut vm.g_v[gidx as usize], &vm.reader.buf[lo as usize..hi as usize]) {
if !vm_store_gl_global_slow(vm, gidx, u64::MAX, lo, hi) {
return false;
}
}
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
if (vm.ov_mask & 3) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
vm.ov_mask = vm.ov_mask & 0xfc;
}
vm.i_regs[d_abs as usize] = 1;
return true;
}
} else if flags == VM_GL_INTO_VAR_FILE && !vm.safe_mode && vm.prog.aux[aux_off as usize] == VM_TGT_GLOBAL_V {
let sv: Val = vm.v_regs[(v_base + vm.prog.aux[(aux_off + 4) as usize] as u64) as usize];
if sv.has_str_id() {
let sid: StrId = sv.str_id();
let ts = if sid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid)
} else {
vm.str_pool.dyn_slice(sid)
};
if let Some(ci) = vm.streams.find_cached_in_file(ts) {
if !matches!(vm.streams.in_streams[ci as usize].reader.src, ReaderSource::Closed) {
if let Some((lo, hi)) = take_delimited_for(&mut vm.streams.in_streams[ci as usize].reader, sep, false) {
let gidx: u64 = vm.prog.aux[(aux_off + 1) as usize] as u64;
if !vm_store_strnum_inplace_fast(&mut vm.str_pool, &mut vm.g_v[gidx as usize], &vm.streams.in_streams[ci as usize].reader.buf[lo as usize..hi as usize]) {
if !vm_store_gl_global_slow(vm, gidx, ci, lo, hi) {
return false;
}
}
vm.i_regs[d_abs as usize] = 1;
return true;
}
}
}
}
}
}
vm_op_getline_slow(vm, d_abs, aux_off, flags, i_base, v_base, slot_base)
}

pub(crate) fn vm_split_fill_same_count(arr: &mut AwkArray, pool: &mut StrPool, src: &[u8], fields: &[FieldRef], sip: SipKey) -> bool {
let count: u64 = fields.len() as u64;
if count == 0 {
arr.clear(pool);
arr.split_keys = true;
return true;
}
let old_n: u64 = arr.entry_count;
if count <= old_n {
for i in 0..count {
let fr: FieldRef = fields[i as usize];
let sl = if fr.is_modified() {
&src[..0]
} else {
&src[fr.lo as usize..fr.hi() as usize]
};
if !arr.reuse_split_entry_inplace(pool, i, sl) {
return false;
}
}
if count == old_n {
return true;
}
return arr.shrink_split_tail(pool, count, sip);
}
match 'try_16: {
match vm_split_fill_arr(arr, pool, src, fields, sip) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, }
}

pub(crate) fn vm_split_run_fast_slice(fields: &mut Vec<FieldRef>, use_ws: bool, sep: u8, src: &[u8], arr: &mut AwkArray, pool: &mut StrPool, sip: SipKey) -> Option<i64> {
if use_ws {
split_slice_fast_ws(src, fields);
} else {
split_slice_fast_byte(src, sep, fields);
}
let count: u64 = fields.len() as u64;
if vm_split_fill_same_count(arr, pool, src, fields, sip) {
Some(count as i64)
} else {
None
}
}

pub(crate) fn vm_split_run_fast_dyn(vm: &mut Vm, id: u64, lidx: u64, use_ws: bool, sep: u8) -> Option<i64> {
let dyn_b: Bytes = std::mem::replace(&mut vm.str_pool.bufs[lidx as usize].bytes, Bytes::new());
let res: Option<i64> = { let sip = vm.sip_key; vm_split_run_fast_slice(&mut vm.split_rec.fields, use_ws, sep, &dyn_b, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) };
let _ = std::mem::replace(&mut vm.str_pool.bufs[lidx as usize].bytes, dyn_b);
res
}

pub(crate) fn vm_op_split_fast(vm: &mut Vm, d_abs: u64, aux_off: u64, v_base: u64) -> bool {
let arr_flags: u32 = vm.prog.aux[(aux_off + 2) as usize];
if (arr_flags & 3) != VM_ARR_GLOBAL as u32 {
return false;
}
let n_scalar: u32 = vm.prog.aux[(aux_off + 1) as usize];
if n_scalar != 1 && n_scalar != 2 {
return false;
}
let id: u64 = vm.prog.aux[(aux_off + 3) as usize] as u64;
if !vm.globals_arr[id as usize].split_keys || vm.globals_arr[id as usize].active_iters != 0 || vm.globals_arr[id as usize].entry_count == 0 || vm.globals_arr[id as usize].entry_count != vm.globals_arr[id as usize].live_count || vm.globals_arr[id as usize].key_pages.len() != 1 || vm.globals_arr[id as usize].str_id_pages.len() != 1 {
return false;
}
let sbase: u64 = v_base + vm.prog.aux[aux_off as usize] as u64;
let mut use_ws: bool = false;
let mut sep: u8 = 0;
if n_scalar == 1 {
if vm.rs.is_empty() || vm.fs_dirty {
return false;
}
match vm.fs_snap {
FsSnap::DefaultSpace => {
use_ws = true;
},
FsSnap::SingleByte(sb) => {
sep = sb;
},
_ => return false,
}
} else {
let sep_v: Val = vm.v_regs[(sbase + 1) as usize];
if !sep_v.has_str_id() {
return false;
}
let ssid: StrId = sep_v.str_id();
let ssl = if ssid.is_const() {
const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, ssid)
} else {
vm.str_pool.dyn_slice(ssid)
};
if ssl.len() != 1 {
return false;
}
let b0: u8 = ssl[0];
let sep_is_regex: bool = (arr_flags & 4) != 0;
if !sep_is_regex && b0 == b' ' {
use_ws = true;
} else if !(sep_is_regex && vm_is_ere_meta(b0)) {
sep = b0;
} else {
return false;
}
}
let src_v: Val = vm.v_regs[sbase as usize];
let got: Option<i64> = if src_v.is_rec_span() {
if src_v.rec_gen() != vm.rec.gen_ {
return false;
}
let fk: u32 = src_v.id;
if fk == 0 {
if vm.rec.rec0_dirty || matches!(vm.rec.rec0_val, Some(_)) {
return false;
}
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
{ let sip = vm.sip_key; vm_split_run_fast_slice(&mut vm.split_rec.fields, use_ws, sep, r0, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) }
} else {
if !vm.rec.split_done && (vm.rec.fields.len() as u64) < fk as u64 {
{ let enc = vm.enc; vm.rec.ensure_field(fk, &*vm.reader.buf, &mut vm.re_cache, enc) };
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
if lo >= hi || hi > r0.len() as u64 {
return false;
}
{ let src = &r0[lo as usize..hi as usize]; let sip = vm.sip_key; vm_split_run_fast_slice(&mut vm.split_rec.fields, use_ws, sep, src, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) }
}
} else if src_v.has_str_id() {
let sid: StrId = src_v.str_id();
if sid.is_const() {
let sl = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid);
{ let sip = vm.sip_key; vm_split_run_fast_slice(&mut vm.split_rec.fields, use_ws, sep, sl, &mut vm.globals_arr[id as usize], &mut vm.str_pool, sip) }
} else {
vm_split_run_fast_dyn(vm, id, sid.index(), use_ws, sep)
}
} else {
None
};
match got {
Some(c) => {
vm_set_vreg(vm, d_abs, Val::int(c));
true
},
None => false,
}
}
