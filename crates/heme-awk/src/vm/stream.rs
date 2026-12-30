//! `apps/bawk2/vm/stream.blood`.
use crate::*;

// ============================================================================
// Sound SIMD Prefilter
// ============================================================================
pub(crate) fn vm_needle_safe(needle: &[u8], rs_byte: u8) -> bool {
!needle.is_empty() && rt::bytes::find_byte(needle, 0, needle.len() as u64, rs_byte) >= needle.len() as u64
}

pub(crate) fn vm_prefilter_valid_for_rs(pf: &Prefilter, rs_byte: u8) -> bool {
match pf {
Prefilter::Any => false,
Prefilter::Never => true,
Prefilter::ReqLit { needle, .. } => vm_needle_safe(needle, rs_byte),
Prefilter::All(needles) => {
if needles.is_empty() {
return false;
}
for i in 0..needles.len() as u64 {
if !vm_needle_safe(&needles[i as usize], rs_byte) {
return false;
}
}
true
},
Prefilter::AnyOf { needles, .. } => {
if needles.is_empty() || needles.len() > 16 {
return false;
}
for i in 0..needles.len() as u64 {
if !vm_needle_safe(&needles[i as usize], rs_byte) {
return false;
}
}
true
},
}
}

#[inline(always)]
pub(crate) fn vm_mask64(s: &[u8], at: u64, vb: U8x32) -> u64 {
let w0_: &[_; 64] = rt::window(s, at);
let m0: u32 = U8x32::load(w0_, 0).eq(vb).bitmask();
let m1: u32 = U8x32::load(w0_, 32).eq(vb).bitmask();
m0 as u64 | ((m1 as u64) << 32)
}

pub(crate) fn vm_count_byte_in(buf: &[u8], lo: u64, hi: u64, b: u8) -> u64 {
if lo >= hi || hi > buf.len() as u64 {
return 0;
}
let mut cnt: u64 = 0;
let mut at: u64 = lo;
if hi.wrapping_sub(at) >= 64 {
let vb: U8x32 = U8x32::splat(b);
let lim: u64 = hi.wrapping_sub(64);
while at <= lim {
cnt = cnt.wrapping_add(vm_mask64(buf, at, vb).count_ones() as u64);
at = at.wrapping_add(64);
}
}
while at < hi {
if buf[at as usize] == b {
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(1);
}
cnt
}

#[inline(always)]
pub(crate) fn vm_rfind_byte(buf: &[u8], lo: u64, hi: u64, b: u8) -> Option<u64> {
if lo >= hi || hi > buf.len() as u64 {
return None;
}
if buf[hi.wrapping_sub(1) as usize] == b {
return Some(hi.wrapping_sub(1));
}
let mut i: u64 = hi.wrapping_sub(1);
if i.wrapping_sub(lo) >= 64 {
let vb: U8x32 = U8x32::splat(b);
while i.wrapping_sub(lo) >= 64 {
i = i.wrapping_sub(64);
let m: u64 = vm_mask64(buf, i, vb);
if m != 0 {
return Some(i.wrapping_add(63).wrapping_sub(m.leading_zeros() as u64));
}
}
}
while i > lo {
i = i.wrapping_sub(1);
if buf[i as usize] == b {
return Some(i);
}
}
None
}

pub(crate) fn vm_add_skipped_nr(vm: &mut Vm, skipped: u64) {
vm.nr = vm_wrap_add(vm.nr, skipped as i64);
vm.fnr = vm_wrap_add(vm.fnr, skipped as i64);
if (vm.ov_mask & 3) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
vm.ov_mask = vm.ov_mask & 0xfc;
}
}

/// Skips complete non-matching records already buffered in `vm.reader.buf`, counting skipped `RS`
/// bytes into `NR` and `FNR` only when `needs_nr` is true. Returns `true` when the next record
/// is already guaranteed to satisfy `plan` (every needle is `RS`-free).
/// Returns `0` if no candidate remains in buffer, `1` if positioned at a candidate needing `matches_rec_rest`,
/// or `2` if positioned at a candidate guaranteed to satisfy `plan`.
pub(crate) fn vm_prefilter_skip_buffered(vm: &mut Vm, plan: &PrefilterPlan, rs_byte: u8, needs_nr: bool) -> u8 {
let blen: u64 = vm.reader.buf.len() as u64;
let pos: u64 = vm.reader.pos;
if pos >= blen {
return 0;
}
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let buf = &held_1[..];
match plan.first_hit(buf, pos) {
Some(hit) => {
let rec_start: u64 = match vm_rfind_byte(buf, pos, hit, rs_byte) {
Some(rs_pos) => rs_pos + 1,
None => pos,
};
if rec_start > pos {
if needs_nr {
{ let skipped = vm_count_byte_in(buf, pos, rec_start, rs_byte); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = rec_start;
vm.reader.at_stream_start = false;
}
if plan.hit_proves_match() {
2
} else {
1
}
},
None => {
if vm.reader.eof {
if needs_nr {
let mut mut_skip: u64 = vm_count_byte_in(buf, pos, blen, rs_byte);
if buf[(blen - 1) as usize] != rs_byte {
mut_skip += 1;
}
vm_add_skipped_nr(vm, mut_skip);
}
vm.reader.pos = blen;
vm.reader.at_stream_start = false;
} else if let Some(last_rs) = vm_rfind_byte(buf, pos, blen, rs_byte) {
let skip_end: u64 = last_rs + 1;
if needs_nr {
{ let skipped = vm_count_byte_in(buf, pos, skip_end, rs_byte); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = skip_end;
vm.reader.at_stream_start = false;
}
0
},
}
}

pub(crate) fn vm_rule_is_empty(code: &[Instr], entry: u32, end: u32) -> bool {
for i in entry as u64..end as u64 {
if code[i as usize].op != OP_NOP && !(code[i as usize].op == OP_EXIT_PROG && code[i as usize].flags == 0) {
return false;
}
}
true
}

pub(crate) fn vm_skip_buffered_records(vm: &mut Vm, rs_b: u8, needs_nr: bool) -> bool {
let blen: u64 = vm.reader.buf.len() as u64;
let pos: u64 = vm.reader.pos;
if pos >= blen {
return false;
}
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
let Some(last_rs) = vm_rfind_byte(rbuf, pos, blen, rs_b) else {
return false;
};
if needs_nr {
{ let skipped = vm_count_byte_in(rbuf, pos, last_rs + 1, rs_b); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = last_rs + 1;
vm.reader.at_stream_start = false;
true
}

// ============================================================================
// Top-Level Execution, Cleanup & Pool-Balance Verification
// ============================================================================
/// Returns `true` iff `code[entry..end]` (ignoring a single trailing `OP_EXIT_PROG 0`) is
/// strictly `print` or `print $0` with no redirection and no wide operands.
pub(crate) fn vm_rule_is_print_rec(code: &[Instr], entry: u32, end: u32) -> bool {
let mut e: u64 = end as u64;
let s: u64 = entry as u64;
if e > s && code[(e - 1) as usize].op == OP_EXIT_PROG && code[(e - 1) as usize].flags == 0 {
e -= 1;
}
if e == s + 1 {
let ins: Instr = code[s as usize];
return ins.op == OP_PRINT_REC && ins.flags == 0;
}
if e == s + 2 {
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
return i0.op == OP_LD_FLD_V && (i0.flags & 1) != 0 && i0.a == 0 && i0.dst != WIDE_OPERAND && i1.op == OP_PRINT_ARGS && i1.flags == 0 && i1.a == i0.dst && i1.b == 1;
}
false
}

pub(crate) fn vm_is_inc_fg(vm: &Vm, code: &[Instr], p: u64, e: u64) -> Option<u32> {
if e != p + 4 {
return None;
}
let i0: Instr = code[p as usize];
let i1: Instr = code[(p + 1) as usize];
let i2: Instr = code[(p + 2) as usize];
let i3: Instr = code[(p + 3) as usize];
if i0.op == OP_LD_G && i0.flags == BANK_F && i0.dst != WIDE_OPERAND && i0.a != WIDE_OPERAND && i1.op == OP_CONST_F && i1.dst != WIDE_OPERAND && i1.a != WIDE_OPERAND && i1.dst != i0.dst && vm.prog.f_consts[i1.a as u64 as usize] == 1.0 && i2.op == OP_ADD_F && ((i2.a == i0.dst && i2.b == i1.dst) || (i2.a == i1.dst && i2.b == i0.dst)) && i2.dst != WIDE_OPERAND && i3.op == OP_ST_G && (i3.flags & 0x0f) == BANK_F && i3.dst == i0.a && i3.a == i2.dst {
Some(i0.a as u32)
} else {
None
}
}

/// Modes: 1=gsub_lit, 2=sub_chunk, 3=gsub_bs, 4=print_rec, 5=tolower, 6=toupper, 7=sum_len, 8=inc, 9=inc_nonempty.
pub(crate) fn vm_detect_chunk_mode(vm: &Vm, code: &[Instr], entry: u32, end: u32) -> (u32, u32, u8) {
let s: u64 = entry as u64;
let mut e: u64 = end as u64;
if e > s && code[(e - 1) as usize].op == OP_EXIT_PROG && code[(e - 1) as usize].flags == 0 {
e -= 1;
}
if vm_rule_is_print_rec(code, s as u32, e as u32) {
return (0, 0, 4);
}
if let Some(gid) = vm_is_inc_fg(vm, code, s, e) {
return (gid, 0, 8);
}
if e == s + 9 && let Some(gid) = vm_is_inc_fg(vm, code, s + 5, e) {
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
let i2: Instr = code[(s + 2) as usize];
let i3: Instr = code[(s + 3) as usize];
let i4: Instr = code[(s + 4) as usize];
let rel: u8 = i3.flags & 0x3f;
if i0.op == OP_LD_SPEC && i0.a as u32 == VM_SPEC_NF && i0.dst != WIDE_OPERAND && i1.op == OP_CONST_I && i1.a != WIDE_OPERAND && vm.prog.i_consts[i1.a as u64 as usize] == 0 && i1.dst != WIDE_OPERAND && i2.op == OP_I2V && i2.a == i1.dst && i2.dst != WIDE_OPERAND && i2.dst != i0.dst && i3.op == OP_CMP_V && i3.dst != WIDE_OPERAND && ((rel == 2 && i3.a == i2.dst && i3.b == i0.dst) || (rel == 4 && i3.a == i0.dst && i3.b == i2.dst)) && i4.op == OP_JMP_FALSE && i4.dst == i3.dst && decode_jump_target(i4.a, i4.b) as u64 == e {
return (gid, 0, 9);
}
}
if e >= s + 3 && code[s as usize].op == OP_LD_FLD_V && (code[s as usize].flags & 1) != 0 && code[s as usize].a == 0 && code[s as usize].dst != WIDE_OPERAND {
let i1: Instr = code[(s + 1) as usize];
let bt: u8 = i1.flags & 0x7f;
if i1.op == OP_CALL_BUILTIN && i1.a == code[s as usize].dst && i1.b == 1 && i1.dst != WIDE_OPERAND {
if e == s + 3 && (bt == VM_BUILTIN_TOLOWER || bt == VM_BUILTIN_TOUPPER) && code[(s + 2) as usize].op == OP_PRINT_ARGS && code[(s + 2) as usize].flags == 0 && code[(s + 2) as usize].a == i1.dst && code[(s + 2) as usize].b == 1 {
return (0, 0, if bt == VM_BUILTIN_TOLOWER {
5
} else {
6
});
}
if e == s + 6 && bt == VM_BUILTIN_LENGTH {
let i2: Instr = code[(s + 2) as usize];
let i3: Instr = code[(s + 3) as usize];
let i4: Instr = code[(s + 4) as usize];
let i5: Instr = code[(s + 5) as usize];
if i2.op == OP_LD_G && i2.flags == BANK_F && i2.dst != WIDE_OPERAND && i2.a != WIDE_OPERAND && i3.op == OP_V2F && i3.a == i1.dst && i3.dst != WIDE_OPERAND && i3.dst != i2.dst && i4.op == OP_ADD_F && i4.dst != WIDE_OPERAND && ((i4.a == i2.dst && i4.b == i3.dst) || (i4.a == i3.dst && i4.b == i2.dst)) && i5.op == OP_ST_G && (i5.flags & 0x0f) == BANK_F && i5.dst == i2.a && i5.a == i4.dst {
return (i2.a as u32, 0, 7);
}
}
}
}
if e < s + 3 || e > s + 4 {
return (0, 0, 0);
}
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
let aoff: u64 = i1.a as u64;
if i0.op != OP_CONST_S || i0.dst == WIDE_OPERAND || i0.a == WIDE_OPERAND || i1.op != OP_SUB_OP || (i1.flags != 0 && i1.flags != 1) || i1.b != 0 || i1.a == WIDE_OPERAND || !vm_rule_is_print_rec(code, (s + 2) as u32, e as u32) || aoff + 4 >= vm.prog.aux.len() as u64 || vm.prog.aux[aoff as usize] != 0 || vm.prog.aux[(aoff + 3) as usize] != VM_TGT_FLD_CONST || vm.prog.aux[(aoff + 4) as usize] != 0 || vm.prog.aux[(aoff + 2) as usize] != i0.dst as u32 {
return (0, 0, 0);
}
let re_idx: u32 = vm.prog.aux[(aoff + 1) as usize];
if re_idx as u64 >= vm.prog.regex_handles.len() as u64 {
return (0, 0, 0);
}
let h: RegexHandle = vm.prog.regex_handles[re_idx as u64 as usize];
let is_lit: bool = vm.re_cache.is_nl_free_literal(h);
let is_bs: bool = (if !is_lit && let Some(ri) = vm.re_cache.resolve_live_idx(h) && let Some((set, _)) = vm.re_cache.byteset_at_idx(ri) && !set.contains(b'\n') { true } else { false });
if !is_lit && !is_bs {
return (0, 0, 0);
}
let sid: StrId = StrId::from_const(i0.a as u32);
let repl = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, sid);
if repl.len() as u64 > (if is_bs && i1.flags == 1 {
16
} else {
4_096
}) || rt::bytes::find_byte2(repl, 0, repl.len() as u64, b'&', b'\\') < repl.len() as u64 {
return (0, 0, 0);
}
(re_idx, sid.raw, if i1.flags == 0 {
2
} else if is_bs {
3
} else {
1
})
}

/// Maximum buffered span eligible for chunk mode. For expanding literal `gsub` (`cm_mode == 1`),
/// caps the chunk so worst-case output stays `<= MAX_STR_BYTES`, letting larger chunks fall
/// through to per-record `ere_subst_into(..., MAX_STR_BYTES)`.
pub(crate) fn vm_chunk_max_bytes(vm: &Vm, cm_arg: u32, cm_sid: u32, cm_mode: u8) -> u64 {
if cm_mode == 3 {
return 131_072;
}
if cm_mode != 1 {
return 1_048_576;
}
if cm_arg as u64 >= vm.prog.regex_handles.len() as u64 {
return 0;
}
let repl = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, StrId { raw: cm_sid });
let rlen: u64 = repl.len() as u64;
let h: RegexHandle = vm.prog.regex_handles[cm_arg as u64 as usize];
let Some(m) = ere_literal_len(&vm.re_cache, h) else {
return 0;
};
if m == 0 {
return 0;
}
if rlen > m {
let cap_c: u64 = (MAX_STR_BYTES / rlen) * m;
if cap_c < 1_048_576 {
return cap_c;
}
}
1_048_576
}

pub(crate) fn vm_sub_chunk_into(cache: &mut RegexCache, h: RegexHandle, repl: &[u8], src: &[u8], out: &mut Bytes) -> Option<u64> {
let Some(ri) = cache.resolve_live_idx(h) else {
return None;
};
let Some(mut m) = cache.find_from_idx(ri, src, 0, 0) else {
return None;
};
let n: u64 = src.len() as u64;
out.clear();
if (out.capacity() as u64) < n.wrapping_add(256) {
bytes_reserve(out, n.wrapping_add(256));
}
let mut cur: u64 = 0;
loop {
if m.lo > cur {
rt::push_bytes(out, &src[cur as usize..m.lo as usize]);
}
if !repl.is_empty() {
rt::push_bytes(out, repl);
}
let nl: u64 = rt::bytes::find_byte(src, m.hi, n, b'\n');
if nl >= n {
cur = m.hi;
break;
}
rt::push_bytes(out, &src[m.hi as usize..nl.wrapping_add(1) as usize]);
cur = nl.wrapping_add(1);
if cur >= n {
break;
}
let Some(nxt) = cache.find_from_idx(ri, src, cur, cur) else {
break;
};
m = nxt;
}
if cur < n {
rt::push_bytes(out, &src[cur as usize..n as usize]);
}
Some(out.len() as u64)
}

pub(crate) fn vm_count_nonempty_lines(buf: &[u8], lo: u64, hi: u64, is_ws: bool) -> u64 {
let mut cnt: u64 = 0;
let mut at: u64 = lo;
let vnl: U8x32 = U8x32::splat(b'\n');
let mut has_tok: bool = false;
while at.wrapping_add(64) <= hi {
let nl: u64 = vm_mask64(buf, at, vnl);
if !is_ws {
cnt = cnt.wrapping_add((nl.count_ones() as u64).wrapping_sub((nl & ((nl << 1) | (if has_tok {
0
} else {
1
}))).count_ones() as u64));
has_tok = (nl >> 63) == 0;
} else {
let non: u64 = rt::bytes::mask64_3(buf, at, b' ', b'\t', b'\n') ^ 0xffff_ffff_ffff_ffff;
if non == 0 {
if nl != 0 && has_tok {
cnt = cnt.wrapping_add(1);
has_tok = false;
}
} else {
let mut prev: u64 = 0;
let mut rem: u64 = nl;
while rem != 0 {
let b: u64 = rem.trailing_zeros() as u64;
rem = rem & rem.wrapping_sub(1);
if has_tok || (non.wrapping_shr(prev as u32) & 1u64.wrapping_shl(b.wrapping_sub(prev) as u32).wrapping_sub(1)) != 0 {
cnt = cnt.wrapping_add(1);
}
has_tok = false;
prev = b.wrapping_add(1);
}
if prev < 64 && non.wrapping_shr(prev as u32) != 0 {
has_tok = true;
}
}
}
at = at.wrapping_add(64);
}
while at < hi {
let c: u8 = buf[at as usize];
if c == b'\n' {
if has_tok {
cnt = cnt.wrapping_add(1);
}
has_tok = false;
} else if !is_ws || (c != b' ' && c != b'\t') {
has_tok = true;
}
at = at.wrapping_add(1);
}
cnt
}

/// Single-pass chunk plan for `RS == "\n"` with default-whitespace or single-byte ASCII `FS`.
/// `kind`: 0=none, 1=sum_fld, 2=cnt_cmp, 3=grp_add_fld, 4=grp_add_const, 5=print_2, 6=print_3.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldStreamPlan {
pub kind: u8,
pub rel_tag: u8,
pub has_cmp: bool,
pub has_int_cmp: bool,
pub cmp_k: u8,
pub k0: u8,
pub k1: u8,
pub k2: u8,
pub slot: u32,
pub cmp_val: f64,
pub cmp_i: i64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FieldSep {
DefaultSpace,
Byte(u8),
}

pub(crate) fn field_stream_plan_none() -> FieldStreamPlan {
FieldStreamPlan { kind: 0, rel_tag: 0, has_cmp: false, has_int_cmp: false, cmp_k: 0, k0: 0, k1: 0, k2: 0, slot: 0, cmp_val: 0.0, cmp_i: 0 }
}

#[inline(always)]
pub(crate) fn fs_is_const_fld(ins: Instr, op: u8) -> bool {
ins.op == op && (ins.flags & 1) != 0 && ins.dst != WIDE_OPERAND && ins.a >= 1 && ins.a <= 32
}

#[inline(always)]
pub(crate) fn vm_field_sep(snap: FsSnap) -> Option<FieldSep> {
match snap {
FsSnap::DefaultSpace => Some(FieldSep::DefaultSpace),
FsSnap::SingleByte(sep) if sep < 0x80 && sep != b' ' && sep != b'\n' => Some(FieldSep::Byte(sep)),
FsSnap::SingleByte(_) | FsSnap::ParagraphByte(_) | FsSnap::EmptyChars | FsSnap::Regex(_) | FsSnap::ParagraphRegex(_) => None,
}
}

#[inline(always)]
pub(crate) fn vm_fs_applies(vm: &Vm, p: FieldStreamPlan) -> bool {
p.kind != 0 && vm.rs.len() == 1 && (&vm.rs)[0] == b'\n' && matches!(vm_field_sep(vm.fs_snap), Some(_)) && (p.kind < 5 || (vm.ofs.len() == 1 && vm.ors.len() == 1))
}

pub(crate) fn vm_detect_field_stream(vm: &Vm, code: &[Instr], entry: u32, end: u32) -> FieldStreamPlan {
let mut p: FieldStreamPlan = field_stream_plan_none();
let mut s: u64 = entry as u64;
let mut e: u64 = end as u64;
if e > s && code[(e - 1) as usize].op == OP_EXIT_PROG && code[(e - 1) as usize].flags == 0 {
e -= 1;
}
if e >= s + 6 {
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
let i2: Instr = code[(s + 2) as usize];
let rt: u8 = i1.flags & 0x0f;
let jt: i32 = decode_jump_target(i2.a, i2.b);
if i0.op == OP_CONST_F && i0.dst != WIDE_OPERAND && i0.a != WIDE_OPERAND && (i0.a as u64) < vm.prog.f_consts.len() as u64 && i1.op == OP_CMP_FIELD_NUM && (i1.flags & 0x10) != 0 && rt <= 5 && i1.a >= 1 && i1.a <= 32 && i1.b == i0.dst && i1.dst != WIDE_OPERAND && i2.op == OP_JMP_FALSE && i2.dst == i1.dst && jt >= 0 && jt as u64 == e {
let cv: f64 = vm.prog.f_consts[i0.a as u64 as usize];
p.has_cmp = true;
p.rel_tag = rt;
p.cmp_k = i1.a as u8;
p.cmp_val = cv;
p.has_int_cmp = vm_is_exact_i53(cv);
p.cmp_i = if p.has_int_cmp {
cv as i64
} else {
0
};
s += 3;
}
}
let rem: u64 = e - s;
if rem == 4 {
if p.has_cmp && let Some(gid) = vm_is_inc_fg(vm, code, s, e) && (gid as u64) < vm.g_f.len() as u64 {
p.kind = 2;
p.slot = gid;
return p;
}
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
let i2: Instr = code[(s + 2) as usize];
let i3: Instr = code[(s + 3) as usize];
if i0.dst != i1.dst && i2.op == OP_ADD_F && i2.dst != WIDE_OPERAND && ((i2.a == i0.dst && i2.b == i1.dst) || (i2.a == i1.dst && i2.b == i0.dst)) && i3.op == OP_ST_G && (i3.flags & 0x0f) == BANK_F && i3.a == i2.dst && i3.dst != WIDE_OPERAND && (i3.dst as u64) < vm.g_f.len() as u64 {
if i0.op == OP_LD_G && i0.flags == BANK_F && i0.dst != WIDE_OPERAND && i0.a == i3.dst && fs_is_const_fld(i1, OP_LD_FLD_NUM) {
p.kind = 1;
p.k0 = i1.a as u8;
p.slot = i3.dst as u32;
return p;
}
if i1.op == OP_LD_G && i1.flags == BANK_F && i1.dst != WIDE_OPERAND && i1.a == i3.dst && fs_is_const_fld(i0, OP_LD_FLD_NUM) {
p.kind = 1;
p.k0 = i0.a as u8;
p.slot = i3.dst as u32;
return p;
}
}
if i3.op == OP_PRINT_ARGS && i3.flags == 0 && i3.a != WIDE_OPERAND && i3.b == 3 && fs_is_const_fld(i0, OP_LD_FLD_V) && fs_is_const_fld(i1, OP_LD_FLD_V) && fs_is_const_fld(i2, OP_LD_FLD_V) && i0.dst == i3.a && i1.dst as u32 == i3.a as u32 + 1 && i2.dst as u32 == i3.a as u32 + 2 {
p.kind = 6;
p.k0 = i0.a as u8;
p.k1 = i1.a as u8;
p.k2 = i2.a as u8;
return p;
}
} else if rem == 3 {
let i0: Instr = code[s as usize];
let i1: Instr = code[(s + 1) as usize];
let i2: Instr = code[(s + 2) as usize];
if fs_is_const_fld(i0, OP_LD_FLD_V) && i2.op == OP_ARR_ADD && (i2.flags & 3) == VM_ARR_GLOBAL && i2.a == i0.dst && i2.b == i1.dst && i2.dst != WIDE_OPERAND && (i2.dst as u64) < vm.globals_arr.len() as u64 {
if fs_is_const_fld(i1, OP_LD_FLD_NUM) {
p.kind = 3;
p.k0 = i0.a as u8;
p.k1 = i1.a as u8;
p.slot = i2.dst as u32;
return p;
}
if !p.has_cmp && i1.op == OP_CONST_F && i1.dst != WIDE_OPERAND && i1.a != WIDE_OPERAND && (i1.a as u64) < vm.prog.f_consts.len() as u64 {
p.kind = 4;
p.k0 = i0.a as u8;
p.slot = i2.dst as u32;
p.cmp_val = vm.prog.f_consts[i1.a as u64 as usize];
return p;
}
}
if i2.op == OP_PRINT_ARGS && i2.flags == 0 && i2.a != WIDE_OPERAND && i2.b == 2 && fs_is_const_fld(i0, OP_LD_FLD_V) && fs_is_const_fld(i1, OP_LD_FLD_V) && i0.dst == i2.a && i1.dst as u32 == i2.a as u32 + 1 {
p.kind = 5;
p.k0 = i0.a as u8;
p.k1 = i1.a as u8;
return p;
}
}
field_stream_plan_none()
}

#[inline(always)]
pub(crate) fn byte_line_masks64(buf: &[u8], at: u64, sep: u8) -> (u64, u64) {
assert!(at <= buf.len() as u64 && (buf.len() as u64).wrapping_sub(at) >= 64);
let vsep: U8x32 = U8x32::splat(sep);
let vnl: U8x32 = U8x32::splat(b'\n');
let w1_: &[_; 64] = rt::window(buf, at);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let nl_m: u64 = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32);
let sep_m: u64 = v0.eq(vsep).bitmask() as u64 | ((v1.eq(vsep).bitmask() as u64) << 32);
(nl_m, sep_m)
}

#[inline(always)]
pub(crate) fn fs_scan_line(rbuf: &[u8], at: u64, chunk_end: u64, sep: FieldSep, line_end: &mut u64, starts: &mut u64, sent: &mut u64) -> bool {
assert!(at <= chunk_end && chunk_end <= rbuf.len() as u64);
if chunk_end.wrapping_sub(at) >= 64 {
match sep {
FieldSep::DefaultSpace => {
let (nl_m, ws_m) = ws_line_masks64(rbuf, at);
if nl_m != 0 {
let nl_off: u64 = nl_m.trailing_zeros() as u64;
let lm: u64 = 1u64.wrapping_shl(nl_off as u32).wrapping_sub(1);
let non: u64 = (ws_m ^ 0xffff_ffff_ffff_ffff) & lm;
*line_end = at.wrapping_add(nl_off);
*starts = non & ((non << 1) ^ 0xffff_ffff_ffff_ffff);
*sent = ws_m | (lm ^ 0xffff_ffff_ffff_ffff);
return true;
}
},
FieldSep::Byte(b) => {
let (nl_m, d_m) = byte_line_masks64(rbuf, at, b);
if nl_m != 0 {
let nl_off: u64 = nl_m.trailing_zeros() as u64;
let lm: u64 = 1u64.wrapping_shl(nl_off as u32).wrapping_sub(1);
// Non-empty line: field 1 starts at 0; each sep at j < nl_off <= 63 starts a field at j + 1 <= 63.
*line_end = at.wrapping_add(nl_off);
*starts = if nl_off == 0 {
0
} else {
1 | ((d_m & lm) << 1)
};
*sent = d_m | (lm ^ 0xffff_ffff_ffff_ffff);
return true;
}
},
}
*line_end = rt::bytes::find_byte(rbuf, at.wrapping_add(64), chunk_end, b'\n');
return false;
}
*line_end = rt::bytes::find_byte(rbuf, at, chunk_end, b'\n');
false
}

// Scalar out-param (like fs_scan_line) avoids a 24-byte Option return and spills in the hot print loop.
#[inline(always)]
pub(crate) fn fs_field_span_present(rbuf: &[u8], at: u64, line_end: u64, fast: bool, starts: u64, sent: u64, sep: FieldSep, k: u64, present: &mut bool) -> (u64, u64) {
if fast {
let mut s: u64 = starts;
let mut i: u64 = 1;
while i < k {
s = s & s.wrapping_sub(1);
i = i.wrapping_add(1);
}
if s == 0 {
*present = false;
return (0, 0);
}
let lo: u64 = s.trailing_zeros() as u64;
*present = true;
return (at.wrapping_add(lo), at.wrapping_add(lo).wrapping_add(sent.wrapping_shr(lo as u32).trailing_zeros() as u64));
}
let rec = &rbuf[at as usize..line_end as usize];
match sep {
FieldSep::DefaultSpace => {
let (lo, hi) = find_nth_field_ws(rec, k);
*present = lo < hi;
if lo < hi {
(at.wrapping_add(lo), at.wrapping_add(hi))
} else {
(0, 0)
}
},
FieldSep::Byte(b) => match find_nth_field_byte_opt(rec, b, k) {
Some((lo, hi)) => {
*present = true;
(at.wrapping_add(lo), at.wrapping_add(hi))
},
None => {
*present = false;
(0, 0)
},
},
}
}

#[inline(always)]
pub(crate) fn fs_field_span(rbuf: &[u8], at: u64, line_end: u64, fast: bool, starts: u64, sent: u64, sep: FieldSep, k: u64) -> (u64, u64) {
let mut present: bool = false;
fs_field_span_present(rbuf, at, line_end, fast, starts, sent, sep, k, &mut present)
}

#[inline(always)]
pub(crate) fn fs_parse_u64_15(buf: &[u8], lo: u64, hi: u64) -> i64 {
if hi < lo || hi > buf.len() as u64 {
return -1;
}
let n: u64 = hi.wrapping_sub(lo);
if n == 0 || n > 15 {
return -1;
}
let mut v: u64 = 0;
let mut i: u64 = lo;
while i < hi {
let d: u8 = buf[i as usize].wrapping_sub(b'0');
if d > 9 {
return -1;
}
v = v.wrapping_mul(10).wrapping_add(d as u64);
i = i.wrapping_add(1);
}
v as i64
}

#[cold]
pub(crate) fn fs_cmp_cold(vm: &mut Vm, rbuf: &[u8], flo: u64, fhi: u64, p: FieldStreamPlan) -> bool {
let rel: RelOp = vm_rel_from_tag(p.rel_tag);
if flo >= fhi {
return eval_float_rel(rel, 0.0, p.cmp_val);
}
{ let bytes = &rbuf[flo as usize..fhi as usize]; let enc = vm.enc; vm_cmp_field_bytes_vs_num(rel, p.cmp_val, bytes, true, &mut vm.scratch_a, &vm.convfmt, enc) }
}

#[cold]
pub(crate) fn fs_cmp_empty_str(vm: &mut Vm, p: FieldStreamPlan) -> bool {
// Under single-byte FS, an in-range empty field is plain "" (string), while k > NF is uninit (0.0).
{ let rel = vm_rel_from_tag(p.rel_tag); let enc = vm.enc; vm_cmp_field_bytes_vs_num(rel, p.cmp_val, b"", true, &mut vm.scratch_a, &vm.convfmt, enc) }
}

#[inline(always)]
pub(crate) fn fs_cmp_match(vm: &mut Vm, rbuf: &[u8], at: u64, line_end: u64, fast: bool, starts: u64, sent: u64, sep: FieldSep, ck: u64, p: FieldStreamPlan) -> bool {
let mut present: bool = false;
let (flo, fhi) = fs_field_span_present(rbuf, at, line_end, fast, starts, sent, sep, ck, &mut present);
if p.has_int_cmp && flo < fhi {
let v: i64 = fs_parse_u64_15(rbuf, flo, fhi);
if v >= 0 {
return vm_eval_int_rel_tag(p.rel_tag, v, p.cmp_i);
}
}
if flo >= fhi && present {
return fs_cmp_empty_str(vm, p);
}
fs_cmp_cold(vm, rbuf, flo, fhi, p)
}

#[inline(always)]
pub(crate) fn fs_key_slot(buf: &[u8], lo: u64, hi: u64, seed: u64) -> u64 {
let n: u64 = hi.wrapping_sub(lo);
let x: u64 = if n >= 8 {
load_u64_le(buf, lo) ^ load_u64_le(buf, hi.wrapping_sub(8))
} else if n >= 4 {
load_u32_le(buf, lo) as u64 ^ ((load_u32_le(buf, hi.wrapping_sub(4)) as u64) << 32)
} else if n > 0 {
buf[lo as usize] as u64 | ((buf[lo.wrapping_add((n >> 1)) as usize] as u64) << 8) | ((buf[hi.wrapping_sub(1) as usize] as u64) << 16)
} else {
0
};
(x ^ n ^ seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 58
}

#[cold]
pub(crate) fn fs_grp_add_slow(vm: &mut Vm, aid: u64, eidx: u64, delta: f64) {
let _ = vm.globals_arr[aid as usize].add_num_at(&mut vm.str_pool, eidx, delta, &vm.prog.str_blob, &vm.prog.str_spans);
}

#[cold]
pub(crate) fn fs_print_long_3(vm: &mut Vm, rbuf: &[u8], s0: &[u8], s1: &[u8], s2: &[u8], ofs_b: u8, ors_b: u8) -> u8 {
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
rt::push_byte(&mut vm.streams.stdout.buf, ofs_b);
if !s2.is_empty() {
rt::push_bytes(&mut vm.streams.stdout.buf, s2);
}
rt::push_byte(&mut vm.streams.stdout.buf, ors_b);
if vm.streams.stdout.buf.len() as u64 >= OUT_BUF_CAP {
return vm_flush_stdout_checked(vm);
}
0
}

#[inline(always)]
pub(crate) fn vm_fs_sum(vm: &mut Vm, p: FieldStreamPlan, sep: FieldSep, pos: u64, chunk_end: u64) -> u64 {
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
if chunk_end > rbuf.len() as u64 {
return 0;
}
let gid: u64 = p.slot as u64;
let k0: u64 = p.k0 as u64;
let ck: u64 = p.cmp_k as u64;
let mut sum_f: f64 = vm.g_f[gid as usize];
let mut in_int: bool = vm_is_exact_i53(sum_f);
let mut sum_i: i64 = if in_int {
sum_f as i64
} else {
0
};
let mut at: u64 = pos;
let mut lines: u64 = 0;
let mut hits: u64 = 0;
while at < chunk_end {
let mut le: u64 = 0;
let mut st: u64 = 0;
let mut ws: u64 = 0;
let fast: bool = fs_scan_line(rbuf, at, chunk_end, sep, &mut le, &mut st, &mut ws);
lines = lines.wrapping_add(1);
if p.has_cmp && !fs_cmp_match(vm, rbuf, at, le, fast, st, ws, sep, ck, p) {
at = le.wrapping_add(1);
continue;
}
hits = hits.wrapping_add(1);
let (flo, fhi) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k0);
if in_int {
if flo < fhi {
let v: i64 = fs_parse_u64_15(rbuf, flo, fhi);
if v >= 0 && sum_i <= I53_MAX.wrapping_sub(v) {
sum_i = sum_i.wrapping_add(v);
} else {
sum_f = sum_i as f64 + parse_field_f64_fast(&rbuf[flo as usize..fhi as usize]);
in_int = false;
}
}
} else {
sum_f = sum_f + (if flo < fhi {
parse_field_f64_fast(&rbuf[flo as usize..fhi as usize])
} else {
0.0
});
}
at = le.wrapping_add(1);
}
if hits > 0 {
vm.g_f[gid as usize] = if in_int {
sum_i as f64
} else {
sum_f
};
vm.g_f_init[gid as usize] = 1;
}
lines
}

#[inline(always)]
pub(crate) fn vm_fs_cnt(vm: &mut Vm, p: FieldStreamPlan, sep: FieldSep, pos: u64, chunk_end: u64) -> u64 {
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
if chunk_end > rbuf.len() as u64 {
return 0;
}
let gid: u64 = p.slot as u64;
let ck: u64 = p.cmp_k as u64;
let mut at: u64 = pos;
let mut lines: u64 = 0;
let mut hits: u64 = 0;
while at < chunk_end {
let mut le: u64 = 0;
let mut st: u64 = 0;
let mut ws: u64 = 0;
let fast: bool = fs_scan_line(rbuf, at, chunk_end, sep, &mut le, &mut st, &mut ws);
lines = lines.wrapping_add(1);
if fs_cmp_match(vm, rbuf, at, le, fast, st, ws, sep, ck, p) {
hits = hits.wrapping_add(1);
}
at = le.wrapping_add(1);
}
if hits > 0 {
let cur_f: f64 = vm.g_f[gid as usize];
if vm_is_exact_i53(cur_f) && hits <= I53_MAX as u64 && (cur_f as i64) <= I53_MAX.wrapping_sub(hits as i64) {
vm.g_f[gid as usize] = (cur_f as i64).wrapping_add(hits as i64) as f64;
} else {
let mut acc: f64 = cur_f;
for _ in 0..hits {
acc = acc + 1.0;
}
vm.g_f[gid as usize] = acc;
}
vm.g_f_init[gid as usize] = 1;
}
lines
}

#[inline(always)]
pub(crate) fn vm_fs_grp(vm: &mut Vm, p: FieldStreamPlan, sep: FieldSep, pos: u64, chunk_end: u64) -> u64 {
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
if chunk_end > rbuf.len() as u64 {
return 0;
}
let aid: u64 = p.slot as u64;
let k0: u64 = p.k0 as u64;
let k1: u64 = p.k1 as u64;
let ck: u64 = p.cmp_k as u64;
let sip: SipKey = vm.sip_key;
let seed: u64 = awk_hash_key(b"", sip);
let mut cache: [u32; 64] = [u32::MAX; 64];
let mut use_cache: bool = vm.globals_arr[aid as usize].active_iters == 0 && !vm.globals_arr[aid as usize].split_keys && vm.globals_arr[aid as usize].live_count == vm.globals_arr[aid as usize].entry_count && vm.globals_arr[aid as usize].live_count <= 256;
let is_fld: bool = p.kind == 3;
let c_is_i: bool = !is_fld && vm_is_exact_i53(p.cmp_val) && p.cmp_val >= 0.0;
let c_i: i64 = if c_is_i {
p.cmp_val as i64
} else {
0
};
let mut at: u64 = pos;
let mut lines: u64 = 0;
while at < chunk_end {
let mut le: u64 = 0;
let mut st: u64 = 0;
let mut ws: u64 = 0;
let fast: bool = fs_scan_line(rbuf, at, chunk_end, sep, &mut le, &mut st, &mut ws);
lines = lines.wrapping_add(1);
if p.has_cmp && !fs_cmp_match(vm, rbuf, at, le, fast, st, ws, sep, ck, p) {
at = le.wrapping_add(1);
continue;
}
let (klo, khi) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k0);
let key: &[u8] = if klo < khi {
&rbuf[klo as usize..khi as usize]
} else {
b""
};
let mut eidx: u64 = u64::MAX;
let mut cslot: u64 = 0;
if use_cache {
cslot = fs_key_slot(rbuf, klo, khi, seed);
let ce: u32 = cache[cslot as usize];
if ce != u32::MAX && vm.globals_arr[aid as usize].key_eq_at(ce as u64, key) {
eidx = ce as u64;
}
}
if eidx == u64::MAX {
eidx = vm.globals_arr[aid as usize].ensure_entry_h(key, 0, sip);
if use_cache {
if vm.globals_arr[aid as usize].live_count <= 256 && !vm.globals_arr[aid as usize].split_keys && vm.globals_arr[aid as usize].live_count == vm.globals_arr[aid as usize].entry_count && eidx < u32::MAX as u64 {
cache[cslot as usize] = eidx as u32;
} else {
use_cache = false;
}
}
}
if is_fld {
let (vlo, vhi) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k1);
let vi: i64 = if vlo < vhi {
fs_parse_u64_15(rbuf, vlo, vhi)
} else {
0
};
if vi < 0 || !vm.globals_arr[aid as usize].add_int_at(eidx, vi) {
{ let delta = if vlo < vhi {
parse_field_f64_fast(&rbuf[vlo as usize..vhi as usize])
} else {
0.0
}; fs_grp_add_slow(vm, aid, eidx, delta) };
}
} else if !c_is_i || !vm.globals_arr[aid as usize].add_int_at(eidx, c_i) {
fs_grp_add_slow(vm, aid, eidx, p.cmp_val);
}
at = le.wrapping_add(1);
}
lines
}

#[inline(always)]
pub(crate) fn vm_fs_print(vm: &mut Vm, p: FieldStreamPlan, sep: FieldSep, pos: u64, chunk_end: u64, needs_nr: bool) -> u8 {
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
if chunk_end > rbuf.len() as u64 {
return 0;
}
let ofs_b: u8 = (&vm.ofs)[0];
let ors_b: u8 = (&vm.ors)[0];
let is3: bool = p.kind == 6;
let k0: u64 = p.k0 as u64;
let k1: u64 = p.k1 as u64;
let k2: u64 = p.k2 as u64;
let ck: u64 = p.cmp_k as u64;
if vm.streams.stdout.pending_len > 0 {
vm.streams.stdout.flush_pending_borrow(rbuf);
}
let mut at: u64 = pos;
let mut lines: u64 = 0;
while at < chunk_end {
let mut le: u64 = 0;
let mut st: u64 = 0;
let mut ws: u64 = 0;
let fast: bool = fs_scan_line(rbuf, at, chunk_end, sep, &mut le, &mut st, &mut ws);
lines = lines.wrapping_add(1);
if p.has_cmp && !fs_cmp_match(vm, rbuf, at, le, fast, st, ws, sep, ck, p) {
at = le.wrapping_add(1);
continue;
}
let (o0, h0) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k0);
let (o1, h1) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k1);
let l0: u64 = h0.wrapping_sub(o0);
let l1: u64 = h1.wrapping_sub(o1);
let mut rc: u8 = 0;
if !is3 {
if l0 <= 32 && l1 <= 32 {
if !vm.streams.stdout.try_slab_2(rbuf, o0, l0, ofs_b, o1, l1, ors_b) {
rc = vm_slab_prepare(vm, rbuf, 96);
if rc == 0 && !vm.streams.stdout.try_slab_2(rbuf, o0, l0, ofs_b, o1, l1, ors_b) {
rc = vm_print_long_2(vm, rbuf, if l0 > 0 {
&rbuf[o0 as usize..h0 as usize]
} else {
b""
}, ofs_b, if l1 > 0 {
&rbuf[o1 as usize..h1 as usize]
} else {
b""
}, ors_b);
}
}
} else {
rc = vm_print_long_2(vm, rbuf, if l0 > 0 {
&rbuf[o0 as usize..h0 as usize]
} else {
b""
}, ofs_b, if l1 > 0 {
&rbuf[o1 as usize..h1 as usize]
} else {
b""
}, ors_b);
}
} else {
let (o2, h2) = fs_field_span(rbuf, at, le, fast, st, ws, sep, k2);
let l2: u64 = h2.wrapping_sub(o2);
let s0: &[u8] = if l0 > 0 {
&rbuf[o0 as usize..h0 as usize]
} else {
b""
};
let s1: &[u8] = if l1 > 0 {
&rbuf[o1 as usize..h1 as usize]
} else {
b""
};
let s2: &[u8] = if l2 > 0 {
&rbuf[o2 as usize..h2 as usize]
} else {
b""
};
if l0 <= 32 && l1 <= 32 && l2 <= 32 {
if !vm.streams.stdout.try_slab_3_slices(s0, s1, s2, ofs_b, ors_b) {
rc = vm_slab_prepare(vm, rbuf, 128);
if rc == 0 && !vm.streams.stdout.try_slab_3_slices(s0, s1, s2, ofs_b, ors_b) {
rc = fs_print_long_3(vm, rbuf, s0, s1, s2, ofs_b, ors_b);
}
}
} else {
rc = fs_print_long_3(vm, rbuf, s0, s1, s2, ofs_b, ors_b);
}
}
at = le.wrapping_add(1);
if rc != 0 {
if needs_nr {
vm_add_skipped_nr(vm, lines);
}
vm.reader.pos = at;
vm.reader.at_stream_start = false;
return rc;
}
}
if needs_nr {
vm_add_skipped_nr(vm, lines);
}
vm.reader.pos = chunk_end;
vm.reader.at_stream_start = false;
0
}

// Specialize each chunk loop on FieldSep's tag so the per-line scan carries no separator branch.
pub(crate) fn vm_fs_sum_ws(vm: &mut Vm, p: FieldStreamPlan, pos: u64, end: u64) -> u64 {
vm_fs_sum(vm, p, FieldSep::DefaultSpace, pos, end)
}

pub(crate) fn vm_fs_sum_byte(vm: &mut Vm, p: FieldStreamPlan, sep: u8, pos: u64, end: u64) -> u64 {
vm_fs_sum(vm, p, FieldSep::Byte(sep), pos, end)
}

pub(crate) fn vm_fs_cnt_ws(vm: &mut Vm, p: FieldStreamPlan, pos: u64, end: u64) -> u64 {
vm_fs_cnt(vm, p, FieldSep::DefaultSpace, pos, end)
}

pub(crate) fn vm_fs_cnt_byte(vm: &mut Vm, p: FieldStreamPlan, sep: u8, pos: u64, end: u64) -> u64 {
vm_fs_cnt(vm, p, FieldSep::Byte(sep), pos, end)
}

pub(crate) fn vm_fs_grp_ws(vm: &mut Vm, p: FieldStreamPlan, pos: u64, end: u64) -> u64 {
vm_fs_grp(vm, p, FieldSep::DefaultSpace, pos, end)
}

pub(crate) fn vm_fs_grp_byte(vm: &mut Vm, p: FieldStreamPlan, sep: u8, pos: u64, end: u64) -> u64 {
vm_fs_grp(vm, p, FieldSep::Byte(sep), pos, end)
}

pub(crate) fn vm_fs_print_ws(vm: &mut Vm, p: FieldStreamPlan, pos: u64, end: u64, nr: bool) -> u8 {
vm_fs_print(vm, p, FieldSep::DefaultSpace, pos, end, nr)
}

pub(crate) fn vm_fs_print_byte(vm: &mut Vm, p: FieldStreamPlan, sep: u8, pos: u64, end: u64, nr: bool) -> u8 {
vm_fs_print(vm, p, FieldSep::Byte(sep), pos, end, nr)
}

pub(crate) fn vm_run_field_stream(vm: &mut Vm, p: FieldStreamPlan, pos: u64, chunk_end: u64, needs_nr: bool) -> u8 {
let Some(sep) = vm_field_sep(vm.fs_snap) else {
return 0;
};
let lines: u64 = match sep {
FieldSep::DefaultSpace => {
if p.kind >= 5 {
return vm_fs_print_ws(vm, p, pos, chunk_end, needs_nr);
}
if p.kind == 1 {
vm_fs_sum_ws(vm, p, pos, chunk_end)
} else if p.kind == 2 {
vm_fs_cnt_ws(vm, p, pos, chunk_end)
} else {
vm_fs_grp_ws(vm, p, pos, chunk_end)
}
},
FieldSep::Byte(b) => {
if p.kind >= 5 {
return vm_fs_print_byte(vm, p, b, pos, chunk_end, needs_nr);
}
if p.kind == 1 {
vm_fs_sum_byte(vm, p, b, pos, chunk_end)
} else if p.kind == 2 {
vm_fs_cnt_byte(vm, p, b, pos, chunk_end)
} else {
vm_fs_grp_byte(vm, p, b, pos, chunk_end)
}
},
};
if needs_nr {
vm_add_skipped_nr(vm, lines);
}
vm.reader.pos = chunk_end;
vm.reader.at_stream_start = false;
0
}

pub(crate) fn vm_pf_count_buffered(vm: &mut Vm, plan: &PrefilterPlan, rs_b: u8, gid: u64, needs_nr: bool) -> bool {
let blen: u64 = vm.reader.buf.len() as u64;
let start_pos: u64 = vm.reader.pos;
if start_pos >= blen {
return true;
}
let cur_f: f64 = vm.g_f[gid as usize];
if !vm_is_exact_i53(cur_f) || cur_f < 0.0 || blen.wrapping_sub(start_pos) > I53_MAX.wrapping_sub(cur_f as i64) as u64 {
return false;
}
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
let vrs: U8x32 = U8x32::splat(rs_b);
let mut cur_pos: u64 = start_pos;
let mut end_pos: u64 = start_pos;
let mut cnt: u64 = 0;
let mut extra_nr: u64 = 0;
while cur_pos < blen {
match plan.first_hit(rbuf, cur_pos) {
Some(hit) => {
let nl_pos: u64 = if blen.wrapping_sub(hit) >= 64 {
let m0: u64 = vm_mask64(rbuf, hit, vrs);
if m0 != 0 {
hit.wrapping_add(m0.trailing_zeros() as u64)
} else {
rt::bytes::find_byte(rbuf, hit.wrapping_add(64), blen, rs_b)
}
} else {
rt::bytes::find_byte(rbuf, hit, blen, rs_b)
};
if nl_pos >= blen {
end_pos = match vm_rfind_byte(rbuf, cur_pos, hit, rs_b) {
Some(rp) => rp.wrapping_add(1),
None => cur_pos,
};
break;
}
cnt = cnt.wrapping_add(1);
cur_pos = nl_pos.wrapping_add(1);
end_pos = cur_pos;
},
None => {
if vm.reader.eof {
end_pos = blen;
if needs_nr && blen > cur_pos && rbuf[blen.wrapping_sub(1) as usize] != rs_b {
extra_nr = 1;
}
} else if let Some(last_rs) = vm_rfind_byte(rbuf, cur_pos, blen, rs_b) {
end_pos = last_rs.wrapping_add(1);
} else {
end_pos = cur_pos;
}
break;
},
}
}
if end_pos > start_pos {
if cnt > 0 {
vm.g_f[gid as usize] = (cur_f as i64).wrapping_add(cnt as i64) as f64;
vm.g_f_init[gid as usize] = 1;
}
if needs_nr {
{ let skipped = vm_count_byte_in(rbuf, start_pos, end_pos, rs_b).wrapping_add(extra_nr); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = end_pos;
vm.reader.at_stream_start = false;
}
true
}
