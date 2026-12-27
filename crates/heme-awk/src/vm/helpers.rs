//! `apps/bawk2/vm/helpers.blood`.
use crate::*;

// ============================================================================
// Slot, Numeric, Regex & Scratch Helpers
// ============================================================================
#[cold]
pub(crate) fn vm_rw_slow(prog: &CompiledProg, pc: u32, slot: u8, raw: u16) -> u32 {
prog.resolve_wide(pc, slot, raw)
}

#[inline(always)]
pub(crate) fn vm_rw(prog: &CompiledProg, pc: u32, slot: u8, raw: u16) -> u32 {
if raw != WIDE_OPERAND {
raw as u32
} else {
vm_rw_slow(prog, pc, slot, raw)
}
}

#[cold]
pub(crate) fn vm_release_dyn_cold(pool: &mut StrPool, id: StrId) {
pool.release(id);
}

#[inline(always)]
pub(crate) fn vm_set_vreg_non_rec(vm: &mut Vm, abs: u64, new_val: Val) {
let old: Val = vm.v_regs[abs as usize];
vm.v_regs[abs as usize] = new_val;
if old.is_rec_span() {
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ 1u64.wrapping_shl(abs as u32));
}
} else if old.has_str_id() && old.str_id().is_dyn() {
vm_release_dyn_cold(&mut vm.str_pool, old.str_id());
}
}

#[inline(always)]
pub(crate) fn vm_set_vreg_rec_span(vm: &mut Vm, abs: u64, new_val: Val) {
let old: Val = vm.v_regs[abs as usize];
vm.v_regs[abs as usize] = new_val;
if !old.is_rec_span() {
vm.live_rec_spans = vm.live_rec_spans.wrapping_add(1);
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask | 1u64.wrapping_shl(abs as u32);
}
if old.has_str_id() && old.str_id().is_dyn() {
vm_release_dyn_cold(&mut vm.str_pool, old.str_id());
}
}
}

#[inline(always)]
pub(crate) fn vm_set_vreg(vm: &mut Vm, abs: u64, new_val: Val) {
let old: Val = vm.v_regs[abs as usize];
if old.is_rec_span() {
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ 1u64.wrapping_shl(abs as u32));
}
}
if new_val.is_rec_span() {
vm.live_rec_spans = vm.live_rec_spans.wrapping_add(1);
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask | 1u64.wrapping_shl(abs as u32);
}
}
vm.v_regs[abs as usize] = new_val;
if old.has_str_id() && old.str_id().is_dyn() {
vm_release_dyn_cold(&mut vm.str_pool, old.str_id());
}
}

#[inline(always)]
pub(crate) fn vm_take_vreg(vm: &mut Vm, abs: u64) -> Val {
let v: Val = move_slot(&mut vm.v_regs[abs as usize]);
if v.is_rec_span() {
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ 1u64.wrapping_shl(abs as u32));
}
}
v
}

#[inline(always)]
pub(crate) fn vm_drop_vreg(vm: &mut Vm, abs: u64) {
let old: Val = vm.v_regs[abs as usize];
if old.is_rec_span() {
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ 1u64.wrapping_shl(abs as u32));
}
}
vm.v_regs[abs as usize] = Val::uninit();
if old.has_str_id() && old.str_id().is_dyn() {
vm_release_dyn_cold(&mut vm.str_pool, old.str_id());
}
}

pub(crate) fn vm_clear_rec_ovs(vm: &mut Vm) {
if (vm.ov_mask & 1) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nr_ov);
}
if (vm.ov_mask & 2) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
}
if (vm.ov_mask & 4) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nf_ov);
}
vm.ov_mask = vm.ov_mask & 0xf8;
}

#[inline]
pub(crate) fn vm_drop_opt_val(pool: &mut StrPool, opt: &mut Option<Val>) {
if let Some(v) = *opt {
if v.has_str_id() {
pool.release(v.str_id());
}
*opt = None;
}
}

#[inline]
pub(crate) fn vm_set_opt_val(pool: &mut StrPool, opt: &mut Option<Val>, new_val: Option<Val>) {
vm_drop_opt_val(pool, opt);
*opt = new_val;
}

#[inline]
pub(crate) fn vm_clear_val_slot(pool: &mut StrPool, v: Val) {
if v.has_str_id() {
pool.release(v.str_id());
}
}

#[inline]
pub(crate) fn vm_fs_is_regex(snap: FsSnap) -> bool {
matches!(snap, FsSnap::Regex(..)) || matches!(snap, FsSnap::ParagraphRegex(..))
}

pub(crate) fn vm_pin_fs_snap(cache: &mut RegexCache, snap: FsSnap) {
match snap {
FsSnap::Regex(handle) | FsSnap::ParagraphRegex(handle) => cache.pin(handle),
_ => {},
}
}

pub(crate) fn vm_unpin_fs_snap(cache: &mut RegexCache, snap: FsSnap) {
match snap {
FsSnap::Regex(handle) | FsSnap::ParagraphRegex(handle) => cache.unpin(handle),
_ => {},
}
}

pub(crate) fn vm_regex_err(e: &RegexError) -> RuntimeError {
match e {
RegexError::Invalid(msg) => RuntimeError { msg: rt::owned(&msg), safe: false },
RegexError::TooDeep => RuntimeError { msg: Str::lit("regular expression too deeply nested"), safe: false },
RegexError::BudgetExceeded => RuntimeError { msg: Str::lit("regular expression cache budget exceeded"), safe: false },
}
}

#[inline]
pub(crate) fn vm_is_ere_meta(b: u8) -> bool {
b == b'.' || b == b'^' || b == b'$' || b == b'*' || b == b'+' || b == b'?' || b == b'(' || b == b')' || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b'|' || b == b'\\'
}

pub(crate) fn vm_compile_fs_snap_ex(fs_bytes: &[u8], is_paragraph: bool, regex_lit: bool, enc: Encoding, posix_mode: bool, cache: &mut RegexCache) -> Result<FsSnap, RuntimeError> {
if fs_bytes.is_empty() {
return Ok(FsSnap::EmptyChars);
}
if fs_bytes.len() == 1 {
let b: u8 = fs_bytes[0];
if !regex_lit && b == b' ' {
return Ok(FsSnap::DefaultSpace);
}
if !(regex_lit && vm_is_ere_meta(b)) {
if is_paragraph && b != b'\n' {
return Ok(FsSnap::ParagraphByte(b));
}
return Ok(FsSnap::SingleByte(b));
}
}
let h: RegexHandle = cache.get_or_compile(fs_bytes, enc, posix_mode, is_paragraph).map_err(|e| vm_regex_err(&e))?;
cache.pin(h);
if is_paragraph {
Ok(FsSnap::ParagraphRegex(h))
} else {
Ok(FsSnap::Regex(h))
}
}

pub(crate) fn vm_compile_fs_snap(fs_bytes: &[u8], is_paragraph: bool, enc: Encoding, posix_mode: bool, cache: &mut RegexCache) -> Result<FsSnap, RuntimeError> {
vm_compile_fs_snap_ex(fs_bytes, is_paragraph, false, enc, posix_mode, cache)
}

pub(crate) fn vm_sync_fs_snap(vm: &mut Vm) -> Result<(), RuntimeError> {
if !vm.fs_dirty {
match vm.fs_snap {
FsSnap::Regex(handle) | FsSnap::ParagraphRegex(handle) => {
if vm.re_cache.is_live(handle) {
return Ok(());
}
},
_ => return Ok(()),
}
}
let old: FsSnap = vm.fs_snap;
let is_para: bool = vm.rs.is_empty();
let next: FsSnap = { let enc = vm.enc; let posix_mode = vm.posix_mode; vm_compile_fs_snap(&vm.fs, is_para, enc, posix_mode, &mut vm.re_cache) }?;
vm.fs_snap = next;
vm.fs_dirty = false;
vm_unpin_fs_snap(&mut vm.re_cache, old);
Ok(())
}

pub(crate) fn vm_ensure_regex_split_if_dirty(vm: &mut Vm) {
if vm.rec.rec0_dirty && !vm.rec.split_done && vm_fs_is_regex(vm.rec.saved_fs) {
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
}

pub(crate) fn vm_pin_vreg_slow(vm: &mut Vm, abs: u64) -> Result<(), RuntimeError> {
vm_ensure_regex_split_if_dirty(vm);
let pinned: bool = { let enc = vm.enc; pin_slot(&mut vm.str_pool, &mut vm.rec, &*vm.reader.buf, &vm.prog.str_blob, &vm.prog.str_spans, &vm.ofs, &vm.convfmt, enc, &mut vm.v_regs[abs as usize]) }?;
if pinned {
if vm.live_rec_spans > 0 {
vm.live_rec_spans -= 1;
}
if abs < 64 {
vm.rec_span_mask = vm.rec_span_mask & (0xffff_ffff_ffff_ffff ^ (1u64 << abs));
}
};
Ok(())
}

#[inline]
pub(crate) fn vm_pin_vreg(vm: &mut Vm, abs: u64) -> Result<(), RuntimeError> {
if vm.v_regs[abs as usize].is_rec_span() {
vm_pin_vreg_slow(vm, abs)?;
};
Ok(())
}

pub(crate) fn vm_pin_all_vregs(vm: &mut Vm) -> Result<(), RuntimeError> {
if vm.live_rec_spans == 0 {
return Ok(());
}
vm_ensure_regex_split_if_dirty(vm);
for v_reg in vm.v_regs.iter_mut() {
if v_reg.is_rec_span() {
let _ = { let enc = vm.enc; pin_slot(&mut vm.str_pool, &mut vm.rec, &*vm.reader.buf, &vm.prog.str_blob, &vm.prog.str_spans, &vm.ofs, &vm.convfmt, enc, v_reg) }?;
}
}
vm.live_rec_spans = 0;
vm.rec_span_mask = 0;
Ok(())
}

#[cold]
pub(crate) fn vm_discard_dead_rec_spans_slow(vm: &mut Vm) {
let limit: u64 = vm.prog.main_n_v as u64;
let n: u64 = if (vm.v_regs.len() as u64) < limit {
vm.v_regs.len() as u64
} else {
limit
};
if n <= 64 {
let mut m: u64 = vm.rec_span_mask;
while m != 0 {
let bit: u64 = m.trailing_zeros() as u64;
if bit < n && vm.v_regs[bit as usize].is_rec_span() {
vm.v_regs[bit as usize] = Val::uninit();
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
}
m = m & m.wrapping_sub(1);
}
vm.rec_span_mask = 0;
if vm.live_rec_spans == 0 {
return;
}
}
for i in 0..n {
if vm.v_regs[i as usize].is_rec_span() {
vm.v_regs[i as usize] = Val::uninit();
if vm.live_rec_spans > 0 {
vm.live_rec_spans = vm.live_rec_spans.wrapping_sub(1);
}
}
}
vm.rec_span_mask = 0;
}

#[inline(always)]
pub(crate) fn vm_discard_dead_rec_spans(vm: &mut Vm) {
let live: u64 = vm.live_rec_spans;
if live == 0 {
return;
}
let limit: u64 = vm.prog.main_n_v as u64;
let vlen: u64 = vm.v_regs.len() as u64;
let n: u64 = if vlen < limit {
vlen
} else {
limit
};
if n <= 64 {
let mut m: u64 = vm.rec_span_mask;
if m != 0 {
let mut cleared: u64 = 0;
while m != 0 {
let bit: u64 = m.trailing_zeros() as u64;
if bit < n && vm.v_regs[bit as usize].is_rec_span() {
vm.v_regs[bit as usize] = Val::uninit();
cleared = cleared.wrapping_add(1);
}
m = m & m.wrapping_sub(1);
}
vm.rec_span_mask = 0;
let rem: u64 = if cleared >= live {
0
} else {
live.wrapping_sub(cleared)
};
vm.live_rec_spans = rem;
if rem == 0 {
return;
}
}
}
vm_discard_dead_rec_spans_slow(vm);
}

#[inline(always)]
pub(crate) fn vm_f64_to_i64(x: f64) -> i64 {
if x > -9_223_372_036_854_775_808.0 && x < 9_223_372_036_854_775_808.0 {
return x as i64;
}
if x.is_nan() {
return 0;
}
if x >= 9_223_372_036_854_775_808.0 {
return i64::MAX;
}
i64::MIN
}

#[inline]
pub(crate) fn vm_is_exact_i53(x: f64) -> bool {
if x.to_bits() != (1u64 << 63) && x >= VM_I53_MIN_F && x <= VM_I53_MAX_F {
return x as i64 as f64 == x;
}
false
}

#[inline(always)]
pub(crate) fn vm_i64_in_i53(x: i64) -> bool {
x >= I53_MIN && x <= I53_MAX
}

#[inline]
pub(crate) fn vm_wrap_add(a: i64, b: i64) -> i64 {
a.wrapping_add(b)
}

#[inline]
pub(crate) fn vm_wrap_sub(a: i64, b: i64) -> i64 {
a.wrapping_sub(b)
}

#[inline]
pub(crate) fn vm_wrap_mul(a: i64, b: i64) -> i64 {
a.wrapping_mul(b)
}

#[inline]
pub(crate) fn vm_checked_i53_mul(a: i64, b: i64, allow_neg_zero: bool) -> Option<i64> {
let ma: i64 = a >> 63;
let aa: i64 = (a ^ ma).wrapping_sub(ma);
let mb: i64 = b >> 63;
let ab: i64 = (b ^ mb).wrapping_sub(mb);
if (aa | ab) <= VM_I53_MUL_FAST {
let p: i64 = a.wrapping_mul(b);
if !allow_neg_zero && p == 0 && (a ^ b) < 0 {
return None;
}
return Some(p);
}
if ab != 0 && aa > I53_MAX / ab {
return None;
}
let p: i64 = a.wrapping_mul(b);
if !allow_neg_zero && p == 0 && (a ^ b) < 0 {
return None;
}
Some(p)
}

#[inline]
pub(crate) fn vm_eval_int_rel_tag(tag: u8, a: i64, b: i64) -> bool {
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

#[inline]
pub(crate) fn vm_rel_from_tag(tag: u8) -> RelOp {
match RelOp::from_u8_tag(tag) {
Some(r) => r,
None => RelOp::Eq,
}
}

#[inline]
pub(crate) fn vm_i64_to_exit_code(x: i64) -> u8 {
(x & 255) as u8
}

#[inline]
pub(crate) fn vm_check_field_idx(raw: i64) -> Result<u32, RuntimeError> {
if raw < 0 || raw > MAX_FIELD_INDEX as i64 {
return Err(RuntimeError { msg: Str::lit("trying to access out of range field"), safe: false });
}
Ok(raw as u32)
}

#[inline(always)]
pub(crate) fn vm_rec0_slice<'a>(rec: &'a RecordState, reader_buf: &'a [u8]) -> &'a [u8] {
if rec.is_owned {
&rec.owned_rec[..]
} else {
&reader_buf[rec.borrow_lo as usize..rec.borrow_hi as usize]
}
}

pub(crate) fn vm_ensure_rec0_ready(vm: &mut Vm) {
if vm.rec.rec0_dirty {
vm_ensure_regex_split_if_dirty(vm);
{ let enc = vm.enc; vm.rec.ensure_rec0(&vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &*vm.reader.buf, &vm.ofs, &vm.convfmt, enc) };
}
}

/// Borrows the bytes of an unmodified `RecSpan` field (`""` when absent/out of bounds).
/// Callers must resolve `ensure_rec0`/`ensure_field` first and handle modified fields separately.
#[inline]
pub(crate) fn vm_recspan_slice<'a>(v: Val, rec: &'a RecordState, reader_buf: &'a [u8]) -> &'a [u8] {
let fk: u32 = v.id;
if fk == 0 {
return vm_rec0_slice(rec, reader_buf);
}
let fidx: u64 = (fk - 1) as u64;
if fidx >= rec.fields.len() as u64 {
return b"";
}
let fr: FieldRef = rec.fields[fidx as usize];
if fr.is_modified() {
return b"";
}
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(rec, reader_buf);
if lo < hi && hi <= r0.len() as u64 {
&r0[lo as usize..hi as usize]
} else {
b""
}
}

#[inline]
pub(crate) fn vm_recspan_absent(v: Val, rec: &RecordState) -> bool {
if v.id == 0 {
return false;
}
let fidx: u64 = (v.id - 1) as u64;
fidx >= rec.fields.len() as u64
}

#[inline]
pub(crate) fn vm_recspan_field_modified(v: Val, rec: &RecordState) -> bool {
if v.id == 0 {
return matches!(rec.rec0_val, Some(_));
}
let fidx: u64 = (v.id - 1) as u64;
fidx < rec.fields.len() as u64 && rec.fields[fidx as usize].is_modified()
}

/// Whether a `RecSpan` carries Strnum provenance (unmodified input field, or `$0` while unmodified).
#[inline]
pub(crate) fn vm_recspan_strnum_eligible(v: Val, rec: &RecordState) -> bool {
if v.id == 0 {
return rec.rec0_strnum;
}
let fidx: u64 = (v.id - 1) as u64;
fidx < rec.fields.len() as u64 && !rec.fields[fidx as usize].is_modified()
}

/// Appends the string representation of a field `k` (`0` = `$0`, `1..`) into `out`.
pub(crate) fn vm_append_field_into(vm: &mut Vm, k: u32, fmt: &[u8], out: &mut Bytes) {
if k == 0 {
if let Some(rv) = vm.rec.rec0_val {
write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, fmt, vm.enc);
return;
}
vm_ensure_rec0_ready(vm);
rt::push_bytes(out, vm_rec0_slice(&vm.rec, &*vm.reader.buf));
return;
}
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (k - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return;
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
write_val_str_into(vm.rec.mod_fields[fr.mod_idx() as u64 as usize], &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, fmt, vm.enc);
} else {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if lo < hi && hi <= r0.len() as u64 {
rt::push_bytes(out, &r0[lo as usize..hi as usize]);
}
}
}

/// Appends a `Val` (including `RecSpan`) into `out` under `convfmt` (`use_ofmt == false`) or `ofmt`.
/// Avoids swapping `vm.ofmt`/`vm.convfmt` on unmodified record spans.
pub(crate) fn vm_append_val_into(vm: &mut Vm, v: Val, use_ofmt: bool, out: &mut Bytes) {
if v.is_rec_span() {
let k: u32 = v.id;
if k == 0 {
if let Some(rv) = vm.rec.rec0_val {
if use_ofmt {
write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.ofmt, vm.enc);
} else {
write_val_str_into(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.convfmt, vm.enc);
}
return;
}
vm_ensure_rec0_ready(vm);
rt::push_bytes(out, vm_rec0_slice(&vm.rec, &*vm.reader.buf));
return;
}
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (k - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return;
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if lo < hi && hi <= r0.len() as u64 {
rt::push_bytes(out, &r0[lo as usize..hi as usize]);
}
return;
}
let mv: Val = vm.rec.mod_fields[fr.mod_idx() as u64 as usize];
if use_ofmt {
write_val_str_into(mv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.ofmt, vm.enc);
} else {
write_val_str_into(mv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.convfmt, vm.enc);
}
return;
}
if use_ofmt {
write_val_str_into(v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.ofmt, vm.enc);
} else {
write_val_str_into(v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, out, &vm.convfmt, vm.enc);
}
}

pub(crate) fn vm_val_to_bytes_into(vm: &mut Vm, v: Val, out: &mut Bytes) {
out.clear();
vm_append_val_into(vm, v, false, out);
}

pub(crate) fn vm_field_to_num(vm: &mut Vm, k: u32) -> f64 {
if k == 0 {
if let Some(rv) = vm.rec.rec0_val {
return val_to_num(rv, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
}
vm_ensure_rec0_ready(vm);
return parse_field_f64_fast(vm_rec0_slice(&vm.rec, &*vm.reader.buf));
}
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (k - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return 0.0;
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
val_to_num(vm.rec.mod_fields[fr.mod_idx() as u64 as usize], &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans)
} else {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
if lo < hi && hi <= r0.len() as u64 {
parse_field_f64_fast(&r0[lo as usize..hi as usize])
} else {
0.0
}
}
}

pub(crate) fn vm_vreg_to_num(vm: &mut Vm, abs: u64) -> Result<f64, RuntimeError> {
let v: Val = vm.v_regs[abs as usize];
if v.is_rec_span() {
if v.rec_gen() != vm.rec.gen_ {
return Err(RuntimeError { msg: Str::lit("stale record span generation"), safe: false });
}
return Ok(vm_field_to_num(vm, v.id));
}
Ok(val_to_num(v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans))
}

pub(crate) fn vm_val_char_len(vm: &mut Vm, v: Val) -> u64 {
if v.is_uninit() {
return 0;
}
if v.is_rec_span() {
let k: u32 = v.id;
if k == 0 {
if matches!(vm.rec.rec0_val, None) {
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
return utf_char_len(vm_rec0_slice(&vm.rec, &*vm.reader.buf), vm.enc);
}
} else {
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
let fidx: u64 = (k - 1) as u64;
if fidx >= vm.rec.fields.len() as u64 {
return 0;
}
let fr: FieldRef = vm.rec.fields[fidx as usize];
if !fr.is_modified() {
let lo: u64 = fr.lo;
let hi: u64 = fr.hi();
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
return if lo < hi && hi <= r0.len() as u64 {
utf_char_len(&r0[lo as usize..hi as usize], vm.enc)
} else {
0
};
}
}
}
if v.has_str_id() {
let id: StrId = v.str_id();
if id.is_const() {
return utf_char_len(const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, id), vm.enc);
}
return utf_char_len(vm.str_pool.dyn_slice(id), vm.enc);
}
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, v, &mut tmp);
let len: u64 = utf_char_len(&tmp, vm.enc);
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
len
}
