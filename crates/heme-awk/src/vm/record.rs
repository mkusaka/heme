//! `apps/bawk2/vm/record.blood`.
use crate::*;

// ============================================================================
// Record & Field Mutation + Special Variables
// ============================================================================
/// Returns `true` when `Vm.before_record_clobber(false)` and `vm_set_field`'s
/// eager regex-`FS` split are both no-ops for an in-bounds field mutation.
#[inline]
pub(crate) fn field_clobber_ready(vm: &Vm) -> bool {
vm.live_rec_spans == 0 && vm.streams.stdout.pending_len == 0 && !vm_fs_is_regex(vm.rec.saved_fs)
}

impl Vm {
/// Single pre-clobber barrier executed before any record backing-byte or field mutation:
/// 1. Ensures regex lazy splitting finishes if `rec0_dirty` and `saved_fs` is a regex.
/// 2. Pins every `RecSpan` across all active `v_regs` (O(1) skip when `live_rec_spans == 0`).
/// 3. Flushes any pending borrowed stdout slice from `reader.buf`.
/// 4. If `detach_rec0` and `!rec.is_owned`, copies `$0` into `rec.owned_rec`.
/// Keep `field_clobber_ready` in sync when adding any step that runs with `detach_rec0 == false`.
pub fn before_record_clobber(&mut self, detach_rec0: bool) -> Result<(), RuntimeError> {
if !detach_rec0 && field_clobber_ready(self) {
return Ok(());
}
vm_ensure_regex_split_if_dirty(self);
if self.live_rec_spans > 0 {
vm_pin_all_vregs(self)?;
}
self.streams.stdout.flush_pending_borrow(&*self.reader.buf);
if detach_rec0 {
self.rec.detach_rec0(&*self.reader.buf);
};
Ok(())
}
}

pub(crate) fn vm_set_rec0_bytes(vm: &mut Vm, data: &[u8], is_strnum: bool) -> Result<(), RuntimeError> {
vm_sync_fs_snap(vm)?;
let old_fs: FsSnap = vm.rec.saved_fs;
vm.rec.reset(&mut vm.str_pool);
if !data.is_empty() {
rt::push_bytes(rt::own_mut(&mut vm.rec.owned_rec), data);
}
vm_finish_owned_rec(vm, old_fs, data.is_empty(), is_strnum);
Ok(())
}

pub(crate) fn vm_finish_rec_replace(vm: &mut Vm, old_fs: FsSnap) {
if !vm_fs_snap_eq(vm.rec.saved_fs, old_fs) {
{ let snap = vm.rec.saved_fs; vm_pin_fs_snap(&mut vm.re_cache, snap) };
vm_unpin_fs_snap(&mut vm.re_cache, old_fs);
}
if (vm.ov_mask & 4) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nf_ov);
vm.ov_mask = vm.ov_mask & 0xfb;
}
}

pub(crate) fn vm_finish_owned_rec(vm: &mut Vm, old_fs: FsSnap, is_empty: bool, is_strnum: bool) {
vm.rec.is_owned = true;
vm.rec.saved_fs = vm.fs_snap;
vm.rec.split_done = is_empty;
vm.rec.rec0_dirty = false;
vm.rec.rec0_strnum = is_strnum;
vm.rec.rec0_val = None;
vm_finish_rec_replace(vm, old_fs);
}

/// Stores an already-owned non-`RecSpan` `Val` into existing 0-based field slot `fidx`
/// and marks `$0` dirty. Caller must ensure `fidx < vm.rec.fields.len()`, satisfy
/// `before_record_clobber(false)` and any regex-`FS` split, and clear `nf_ov` if set.
#[inline]
pub(crate) fn store_field_owned(vm: &mut Vm, fidx: u64, owned: Val) {
let fr: FieldRef = vm.rec.fields[fidx as usize];
if fr.is_modified() {
replace_slot(&mut vm.str_pool, &mut vm.rec.mod_fields[fr.mod_idx() as u64 as usize], owned);
} else {
let midx: u32 = vm.rec.mod_fields.len() as u64 as u32;
vm.rec.mod_fields.push(owned);
vm.rec.mod_count += 1;
vm.rec.fields[fidx as usize] = FieldRef::modified(midx);
}
vm.rec.rec0_dirty = true;
vm.rec.last_hash_val = 0;
vm.rec.rec0_strnum = false;
vm.rec.rec0_val = None;
}

/// Runs `Vm.before_record_clobber(false)`, stores `owned` into field `k` (`0` = `$0`),
/// and always releases the caller's ownership of `owned` (including on failure).
pub(crate) fn commit_field_owned(vm: &mut Vm, k: u32, owned: Val) -> Result<(), RuntimeError> {
let res: Result<(), RuntimeError> = match 'try_1: {
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
match vm_set_field(vm, k, owned) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
vm_clear_val_slot(&mut vm.str_pool, owned);
if let Err(e) = &res {
return Err(e.clone());
};
Ok(())
}

/// Assigns field `k` (`0` = `$0`, `1..=MAX_FIELD_INDEX`) from a non-`RecSpan` `Val` (borrows `val`).
pub(crate) fn vm_set_field(vm: &mut Vm, k: u32, val: Val) -> Result<(), RuntimeError> {
if k == 0 {
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
let res: Result<(), RuntimeError> = match 'try_2: {
match vm_set_rec0_bytes(vm, &tmp, val.is_strnum()) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
if val.is_numeric_only() || val.is_uninit() {
vm.rec.rec0_val = Some(val);
}
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
match &res {
Ok(_) => return Ok(()),
Err(e) => return Err(e.clone()),
}
}
if vm_fs_is_regex(vm.rec.saved_fs) && !vm.rec.split_done {
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
} else {
{ let enc = vm.enc; vm.rec.ensure_field(k, &*vm.reader.buf, &mut vm.re_cache, enc) };
}
let need: u64 = k as u64;
while (vm.rec.fields.len() as u64) < need {
vm.rec.fields.push(FieldRef::span(0, 0));
}
let fidx: u64 = need - 1;
let copied: Val = copy_slot(&mut vm.str_pool, val);
store_field_owned(vm, fidx, copied);
if (vm.ov_mask & 4) != 0 {
vm_drop_opt_val(&mut vm.str_pool, &mut vm.nf_ov);
vm.ov_mask = vm.ov_mask & 0xfb;
};
Ok(())
}

pub(crate) fn vm_get_special_val(vm: &mut Vm, sv: SpecialVar) -> Result<Val, RuntimeError> {
match sv {
SpecialVar::Nf => match vm.nf_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => {
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
Ok(Val::int(vm.rec.fields.len() as u64 as i64))
},
},
SpecialVar::Nr => match vm.nr_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => if vm_i64_in_i53(vm.nr) {
Ok(Val::int(vm.nr))
} else {
Ok(Val::float(vm.nr as f64))
},
},
SpecialVar::Fnr => match vm.fnr_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => if vm_i64_in_i53(vm.fnr) {
Ok(Val::int(vm.fnr))
} else {
Ok(Val::float(vm.fnr as f64))
},
},
SpecialVar::Fs => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.fs)?)),
SpecialVar::Rs => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.rs)?)),
SpecialVar::Ofs => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.ofs)?)),
SpecialVar::Ors => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.ors)?)),
SpecialVar::Ofmt => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.ofmt)?)),
SpecialVar::Convfmt => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.convfmt)?)),
SpecialVar::Subsep => Ok(Val::str_val(vm.str_pool.alloc_bytes(&vm.subsep)?)),
SpecialVar::Rstart => match vm.rstart_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => Ok(Val::num(vm.rstart)),
},
SpecialVar::Rlength => match vm.rlength_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => Ok(Val::num(vm.rlength)),
},
SpecialVar::Filename => Ok({ let src = vm.filename; copy_slot(&mut vm.str_pool, src) }),
SpecialVar::Argc => match vm.argc_ov {
Some(ov) => Ok(copy_slot(&mut vm.str_pool, ov)),
None => Ok(Val::num(vm.argc)),
},
}
}

pub(crate) fn vm_get_special_i64(vm: &mut Vm, sv: SpecialVar) -> Result<i64, RuntimeError> {
match sv {
SpecialVar::Nf => {
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
Ok(vm.rec.fields.len() as u64 as i64)
},
SpecialVar::Nr => Ok(vm.nr),
SpecialVar::Fnr => Ok(vm.fnr),
SpecialVar::Rstart => Ok(vm_f64_to_i64(vm.rstart)),
SpecialVar::Rlength => Ok(vm_f64_to_i64(vm.rlength)),
SpecialVar::Argc => Ok(vm_f64_to_i64(vm.argc)),
_ => {
let v: Val = vm_get_special_val(vm, sv)?;
let n: f64 = val_to_num(v, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
vm_clear_val_slot(&mut vm.str_pool, v);
Ok(vm_f64_to_i64(n))
},
}
}

/// Assigns a special variable from a materialized (non-`RecSpan`) `Val` (borrows `val`).
pub(crate) fn vm_set_special_val(vm: &mut Vm, sv: SpecialVar, val: Val) -> Result<(), RuntimeError> {
let is_num_only: bool = val.is_numeric_only();
let mut ov_new: Option<Val> = if is_num_only {
None
} else {
Some(copy_slot(&mut vm.str_pool, val))
};
match sv {
SpecialVar::Nf => {
let raw_n: f64 = val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
let fnf: f64 = raw_n.trunc();
if raw_n.is_nan() || !raw_n.is_finite() || fnf < 0.0 || fnf > MAX_FIELD_INDEX as f64 {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
return Err(RuntimeError { msg: Str::lit("NF set to negative or out of range value"), safe: false });
}
let brc_res: Result<(), RuntimeError> = match 'try_4: {
match vm.before_record_clobber(false) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
if let Err(e) = &brc_res {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
return Err(e.clone());
}
{ let enc = vm.enc; vm.rec.ensure_field(u32::MAX, &*vm.reader.buf, &mut vm.re_cache, enc) };
let target: u64 = fnf as u64;
let cur: u64 = vm.rec.fields.len() as u64;
if target < cur {
for i in target..cur {
let fr: FieldRef = vm.rec.fields[i as usize];
if fr.is_modified() {
drop_slot(&mut vm.str_pool, &mut vm.rec.mod_fields[fr.mod_idx() as u64 as usize]);
}
}
vm.rec.fields.truncate(target as usize);
} else if target > cur {
while (vm.rec.fields.len() as u64) < target {
vm.rec.fields.push(FieldRef::span(0, 0));
}
}
// POSIX/nawk/gawk: assigning NF always rebuilds $0 with current OFS, even when NF == target.
vm.rec.rec0_dirty = true;
vm.rec.last_hash_val = 0;
vm.rec.rec0_strnum = false;
vm.rec.rec0_val = None;
vm_set_opt_val(&mut vm.str_pool, &mut vm.nf_ov, ov_new);
if matches!(vm.nf_ov, Some(_)) {
vm.ov_mask = vm.ov_mask | 4;
Ok(())
} else {
vm.ov_mask = vm.ov_mask & 0xfb;
Ok(())
}
},
SpecialVar::Nr => {
vm.nr = vm_f64_to_i64(val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans));
vm_set_opt_val(&mut vm.str_pool, &mut vm.nr_ov, ov_new);
if matches!(vm.nr_ov, Some(_)) {
vm.ov_mask = vm.ov_mask | 1;
Ok(())
} else {
vm.ov_mask = vm.ov_mask & 0xfe;
Ok(())
}
},
SpecialVar::Fnr => {
vm.fnr = vm_f64_to_i64(val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans));
vm_set_opt_val(&mut vm.str_pool, &mut vm.fnr_ov, ov_new);
if matches!(vm.fnr_ov, Some(_)) {
vm.ov_mask = vm.ov_mask | 2;
Ok(())
} else {
vm.ov_mask = vm.ov_mask & 0xfd;
Ok(())
}
},
SpecialVar::Rstart => {
vm.rstart = val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
vm_set_opt_val(&mut vm.str_pool, &mut vm.rstart_ov, ov_new);
Ok(())
},
SpecialVar::Rlength => {
vm.rlength = val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
vm_set_opt_val(&mut vm.str_pool, &mut vm.rlength_ov, ov_new);
Ok(())
},
SpecialVar::Argc => {
vm.argc = val_to_num(val, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans);
vm_set_opt_val(&mut vm.str_pool, &mut vm.argc_ov, ov_new);
Ok(())
},
SpecialVar::Filename => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
let id_res: Result<StrId, RuntimeError> = match 'try_7: {
Ok(Ok(match vm.str_pool.alloc_bytes(&tmp) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
match &id_res {
Ok(id) => { replace_slot(&mut vm.str_pool, &mut vm.filename, Val::str_val(*id)); Ok(()) },
Err(e) => Err(e.clone()),
}
},
SpecialVar::Fs => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.fs.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.fs, &tmp);
}
vm.fs_dirty = true;
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Rs => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
let was_empty: bool = vm.rs.is_empty();
vm.rs.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.rs, &tmp);
}
if was_empty != vm.rs.is_empty() {
vm.fs_dirty = true;
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Ofs => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.ofs.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.ofs, &tmp);
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Ors => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.ors.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.ors, &tmp);
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Ofmt => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.ofmt.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.ofmt, &tmp);
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Convfmt => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
if vm.rec.rec0_dirty {
vm_ensure_rec0_ready(vm);
}
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.convfmt.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.convfmt, &tmp);
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
SpecialVar::Subsep => {
vm_drop_opt_val(&mut vm.str_pool, &mut ov_new);
let mut tmp: Bytes = std::mem::replace(&mut vm.scratch_a, Bytes::new());
vm_val_to_bytes_into(vm, val, &mut tmp);
vm.subsep.clear();
if !tmp.is_empty() {
rt::push_bytes(&mut vm.subsep, &tmp);
}
let _ = std::mem::replace(&mut vm.scratch_a, tmp);
Ok(())
},
}
}

impl Vm {
// ============================================================================
// CLI Initialization & Input Stream Progression
// ============================================================================
/// Initializes `ARGV` (`0..=operands.len()`), `ARGC`, and safe-mode input allowlist.
pub fn init_cli_args(&mut self, prog_name: &[u8], operands: Vec<Bytes>) -> Result<(), RuntimeError> {
self.argv_arr.clear(&mut self.str_pool);
let v0: Val = materialize_bytes(&mut self.str_pool, prog_name, true)?;
{ let sip = self.sip_key; self.argv_arr.set(&mut self.str_pool, b"0", v0, sip) };
let mut kbuf: Bytes = Bytes::with_capacity(16);
if self.safe_mode {
self.safe_inputs.clear();
}
for i in 0..operands.len() as u64 {
let op_bytes = &operands[i as usize];
if self.safe_mode {
self.safe_inputs.push(vm_bytes_copy(op_bytes));
}
kbuf.clear();
fmt_u64_into(&mut kbuf, i + 1);
let vi: Val = materialize_bytes(&mut self.str_pool, op_bytes, true)?;
{ let sip = self.sip_key; self.argv_arr.set(&mut self.str_pool, &kbuf, vi, sip) };
}
self.argc = (1 + operands.len() as u64) as f64;
vm_drop_opt_val(&mut self.str_pool, &mut self.argc_ov);
self.argv_cursor = 1;
self.any_file_opened = false;
self.stdin_fallback_done = false;
self.cli_initialized = true;
Ok(())
}
}

impl Vm {
/// Sets `FS` directly (used by CLI `-F` before `-v` and `BEGIN`).
pub fn set_fs(&mut self, fs_bytes: &[u8]) {
self.fs.clear();
if !fs_bytes.is_empty() {
rt::push_bytes(&mut self.fs, fs_bytes);
}
self.fs_dirty = true;
}
}

impl Vm {
/// Applies a `-v var=val` or mid-stream `ARGV` `var=val` assignment with AWK escape unescaping.
pub fn assign_named_var(&mut self, name_bytes: &[u8], raw_val: &[u8]) -> Result<(), RuntimeError> {
if rt::bytes::find_byte(raw_val, 0, raw_val.len() as u64, b'\n') < raw_val.len() as u64 {
return Err(RuntimeError { msg: Str::lit("newline in string"), safe: false });
}
let name: Str = rt::text::from_utf8_lossy(name_bytes);
if name == "ARGV" || name == "ENVIRON" {
return Err(RuntimeError { msg: rt::text(&[&"can't assign to ", &name, &"; it's an array name"]), safe: false });
}
for fi in 0..self.prog.funcs.len() as u64 {
if self.prog.funcs[fi as usize].name == name {
return Err(RuntimeError { msg: rt::text(&[&"can't assign to ", &name, &"; it's a function"]), safe: false });
}
}
let unesc: Bytes = unescape_awk_bytes(raw_val, true);
let val: Val = materialize_bytes(&mut self.str_pool, &unesc, true)?;
if let Some(sv) = classify_special_var(&name) {
let res: Result<(), RuntimeError> = match 'try_10: {
match vm_set_special_val(self, sv, val) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
vm_clear_val_slot(&mut self.str_pool, val);
match &res {
Ok(_) => return Ok(()),
Err(e) => return Err(e.clone()),
}
}
for gi in 0..self.prog.global_names.len() as u64 {
if self.prog.global_names[gi as usize] == name {
if gi < self.prog.global_arr_slot.len() as u64 && self.prog.global_arr_slot[gi as usize] != 0xffff_ffff {
vm_clear_val_slot(&mut self.str_pool, val);
return Err(RuntimeError { msg: rt::text(&[&"can't assign to ", &name, &"; it's an array name"]), safe: false });
}
if gi < self.prog.global_f_slot.len() as u64 {
let fs: u32 = self.prog.global_f_slot[gi as usize];
if fs != 0xffff_ffff {
let fidx: u64 = fs as u64;
self.g_f[fidx as usize] = val_to_num(val, &self.str_pool, &self.prog.str_blob, &self.prog.str_spans);
self.g_f_init[fidx as usize] = 1;
vm_clear_val_slot(&mut self.str_pool, val);
return Ok(());
}
}
replace_slot(&mut self.str_pool, &mut self.g_v[gi as usize], val);
return Ok(());
}
}
vm_clear_val_slot(&mut self.str_pool, val);
Ok(())
}
}

pub(crate) fn vm_safe_input_allowed(vm: &Vm, path: &[u8]) -> bool {
for i in 0..vm.safe_inputs.len() as u64 {
if rt::bytes::eq(&vm.safe_inputs[i as usize], path) {
return true;
}
}
false
}

pub(crate) fn vm_is_win_null(path: &[u8]) -> bool {
{
false
}
}

/// Advances `ARGV` to open the next input file (applying intermediate `var=val` assignments).
/// Falls back to stdin once if zero file operands were opened.
pub(crate) fn vm_open_next_input_file(vm: &mut Vm) -> Result<bool, RuntimeError> {
if !matches!(vm.reader.src, ReaderSource::Closed) {
vm.reader.reset_source(ReaderSource::Closed);
}
let mut kbuf: Bytes = Bytes::with_capacity(16);
loop {
let limit: u64 = if vm.argc > 0.0 && !vm.argc.is_nan() {
if vm.argc >= 9_007_199_254_740_992.0 {
9_007_199_254_740_992
} else {
vm.argc.trunc() as u64
}
} else {
0
};
if vm.argv_cursor >= limit {
break;
}
let idx: u64 = vm.argv_cursor;
vm.argv_cursor += 1;
kbuf.clear();
fmt_u64_into(&mut kbuf, idx);
let Some(av) = ({ let sip = vm.sip_key; vm.argv_arr.get(&kbuf, sip) }) else {
continue;
};
let mut arg_b: Bytes = Bytes::new();
write_val_str_into(av, &vm.str_pool, &vm.prog.str_blob, &vm.prog.str_spans, &mut arg_b, &vm.convfmt, vm.enc);
let aslice = &arg_b[..];
if aslice.is_empty() {
continue;
}
let eq: u64 = rt::bytes::find_byte(aslice, 0, aslice.len() as u64, b'=');
if eq > 0 && eq < aslice.len() as u64 && is_valid_awk_varname(&aslice[..eq as usize]) {
vm.assign_named_var(&aslice[..eq as usize], &aslice[(eq + 1) as usize..aslice.len()])?;
continue;
}
let is_stdin_p: bool = rt::bytes::eq(aslice, b"-") || (!vm.posix_mode && rt::bytes::eq(aslice, b"/dev/stdin"));
if vm.safe_mode && !is_stdin_p && !vm_safe_input_allowed(vm, aslice) {
let shown: Str = rt::OsPath::from_bytes(aslice).display_safe();
return Err(RuntimeError { msg: rt::text(&[&"opening ", &shown, &" is disabled in safe mode"]), safe: true });
}
vm.any_file_opened = true;
vm.fnr = 0;
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
let fn_val: Val = Val::str_val(vm.str_pool.alloc_bytes(aslice)?);
replace_slot(&mut vm.str_pool, &mut vm.filename, fn_val);
if is_stdin_p {
vm.reader.reset_source(ReaderSource::Stdin);
return Ok(true);
}
if vm_is_win_null(aslice) {
vm.reader.reset_source(ReaderSource::Mem);
return Ok(true);
}
let osp: OsPath = rt::OsPath::from_bytes(aslice);
let fd: Fd = match rt::sys::fs::open_os(&osp, OpenHow::Read) { Ok(v) => v, Err(IoError { .. }) => {
let shown: Str = osp.display_safe();
return Err(RuntimeError { msg: rt::text(&[&"can't open file ", &shown]), safe: false });
}, };
vm.reader.reset_source(ReaderSource::File(fd));
return Ok(true);
}
if !vm.any_file_opened && !vm.stdin_fallback_done {
vm.stdin_fallback_done = true;
vm.any_file_opened = true;
vm.fnr = 0;
vm_drop_opt_val(&mut vm.str_pool, &mut vm.fnr_ov);
replace_slot(&mut vm.str_pool, &mut vm.filename, Val::str_val(STR_EMPTY));
vm.reader.reset_source(ReaderSource::Stdin);
return Ok(true);
}
Ok(false)
}

/// Reads the next main-input record into `vm.rec` (or `vm.tmp_rec` when `into_tmp == true`),
/// advancing across `ARGV` files on EOF.
pub(crate) fn vm_read_main_record(vm: &mut Vm, into_tmp: bool) -> Result<bool, RuntimeError> {
loop {
if matches!(vm.reader.src, ReaderSource::Closed) {
if !vm_open_next_input_file(vm)? {
return Ok(false);
}
}
if into_tmp {
let got: bool = { let enc = vm.enc; vm.reader.next_record(&mut vm.tmp_rec, &mut vm.str_pool, &vm.rs, FsSnap::DefaultSpace, &mut vm.re_cache, enc) }?;
if got {
vm.tmp_rec.detach_rec0(&*vm.reader.buf);
return Ok(true);
}
} else {
vm_sync_fs_snap(vm)?;
let old_fs: FsSnap = vm.rec.saved_fs;
let got: bool = { let fs_snap = vm.fs_snap; let enc = vm.enc; vm.reader.next_record(&mut vm.rec, &mut vm.str_pool, &vm.rs, fs_snap, &mut vm.re_cache, enc) }?;
if got {
vm_finish_rec_replace(vm, old_fs);
return Ok(true);
}
}
// Current file reached EOF. Detach `$0` before closing/resetting reader so `END` sees it.
if !into_tmp {
vm.before_record_clobber(true)?;
}
vm.reader.reset_source(ReaderSource::Closed);
if vm.preseeded_reader && !vm.cli_initialized {
return Ok(false);
}
}
}
