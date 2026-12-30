//! `apps/bawk2/vm.blood`.
use crate::*;

// Frames live on the heap; the cap bounds memory when a program recurses forever.
pub(crate) const VM_MAX_CALL_DEPTH: u64 = 100_000;

pub(crate) const VM_NUMLOOP_MAX_REGS: u8 = 32;

pub(crate) const VM_I53_MUL_FAST: i64 = 94_906_265;

pub(crate) const VM_I53_MAX_F: f64 = 9_007_199_254_740_992.0;

pub(crate) const VM_I53_MIN_F: f64 = -9_007_199_254_740_992.0;

pub(crate) const VM_ARR_GLOBAL: u8 = 0;

pub(crate) const VM_ARR_ARGV: u8 = 2;

pub(crate) const VM_ARR_ENVIRON: u8 = 3;

pub(crate) const VM_TGT_FLD_CONST: u32 = 0;

pub(crate) const VM_TGT_FLD_IREG: u32 = 1;

pub(crate) const VM_TGT_GLOBAL_V: u32 = 2;

pub(crate) const VM_TGT_LOCAL_V: u32 = 3;

pub(crate) const VM_TGT_SPECIAL: u32 = 5;

pub(crate) const VM_LDL_PEEK: u8 = 0x20;

pub(crate) const OP_NOP: u8 = 0;

pub(crate) const OP_CONST_I: u8 = 1;

pub(crate) const OP_CONST_F: u8 = 2;

pub(crate) const OP_CONST_S: u8 = 3;

pub(crate) const OP_CONST_U: u8 = 4;

pub(crate) const OP_MOV_I: u8 = 5;

pub(crate) const OP_MOV_F: u8 = 6;

pub(crate) const OP_MOV_V: u8 = 7;

pub(crate) const OP_I2F: u8 = 8;

pub(crate) const OP_F2I: u8 = 9;

pub(crate) const OP_V2I: u8 = 10;

pub(crate) const OP_V2F: u8 = 11;

pub(crate) const OP_I2V: u8 = 12;

pub(crate) const OP_F2V: u8 = 13;

pub(crate) const OP_TO_STR: u8 = 14;

pub(crate) const OP_PIN_V: u8 = 15;

pub(crate) const OP_ADD_I: u8 = 16;

pub(crate) const OP_SUB_I: u8 = 17;

pub(crate) const OP_MUL_I: u8 = 18;

pub(crate) const OP_DIV_MOD_F: u8 = 19;

pub(crate) const OP_ADD_F: u8 = 20;

pub(crate) const OP_SUB_F: u8 = 21;

pub(crate) const OP_MUL_F: u8 = 22;

pub(crate) const OP_NEG_F: u8 = 23;

pub(crate) const OP_POW_F: u8 = 24;

pub(crate) const OP_CONCAT_APPEND: u8 = 25;

pub(crate) const OP_CONCAT_TAKE: u8 = 26;

pub(crate) const OP_CMP_I: u8 = 27;

pub(crate) const OP_CMP_F: u8 = 28;

pub(crate) const OP_CMP_V: u8 = 29;

pub(crate) const OP_CMP_FIELD_NUM: u8 = 30;

pub(crate) const OP_JMP: u8 = 31;

pub(crate) const OP_JMP_TRUE: u8 = 32;

pub(crate) const OP_JMP_FALSE: u8 = 33;

pub(crate) const OP_ENTER_NUM_LOOP: u8 = 34;

pub(crate) const OP_CALL_FN: u8 = 35;

pub(crate) const OP_RET: u8 = 36;

pub(crate) const OP_LD_G: u8 = 37;

pub(crate) const OP_ST_G: u8 = 38;

pub(crate) const OP_LD_L: u8 = 39;

pub(crate) const OP_ST_L: u8 = 40;

pub(crate) const OP_LD_SPEC: u8 = 41;

pub(crate) const OP_ST_SPEC: u8 = 42;

pub(crate) const OP_LD_FLD_V: u8 = 43;

pub(crate) const OP_LD_FLD_NUM: u8 = 44;

pub(crate) const OP_ST_FLD: u8 = 45;

pub(crate) const OP_INC_FLD: u8 = 46;

pub(crate) const OP_NEXT_REC: u8 = 47;

pub(crate) const OP_NEXT_FILE: u8 = 48;

pub(crate) const OP_EXIT_PROG: u8 = 49;

pub(crate) const OP_ARR_LD: u8 = 50;

pub(crate) const OP_ARR_ST: u8 = 51;

pub(crate) const OP_ARR_ADD: u8 = 52;

pub(crate) const OP_ARR_IN: u8 = 53;

pub(crate) const OP_ARR_DEL: u8 = 54;

pub(crate) const OP_ARR_DEL_ALL: u8 = 55;

pub(crate) const OP_ARR_LEN: u8 = 56;

pub(crate) const OP_FOR_IN_BEG: u8 = 57;

pub(crate) const OP_FOR_IN_NEXT: u8 = 58;

pub(crate) const OP_FOR_IN_END: u8 = 59;

pub(crate) const OP_MATCH_CONST: u8 = 60;

pub(crate) const OP_MATCH_DYN: u8 = 61;

pub(crate) const OP_SUB_OP: u8 = 62;

pub(crate) const OP_PRINT_REC: u8 = 63;

pub(crate) const OP_PRINT_ARGS: u8 = 64;

pub(crate) const OP_PRINT_FMT: u8 = 65;

pub(crate) const OP_GETLINE: u8 = 66;

pub(crate) const OP_CALL_BUILTIN: u8 = 67;

pub(crate) const VM_SPEC_NF: u32 = 0;

pub(crate) const VM_SPEC_NR: u32 = 1;

pub(crate) const VM_SPEC_FNR: u32 = 2;

pub(crate) const VM_SPEC_SUBSEP: u32 = 9;

pub(crate) const VM_BUILTIN_INDEX: u8 = 9;

pub(crate) const VM_BUILTIN_LENGTH: u8 = 10;

pub(crate) const VM_BUILTIN_SPLIT: u8 = 12;

pub(crate) const VM_BUILTIN_SUBSTR: u8 = 16;

pub(crate) const VM_BUILTIN_TOLOWER: u8 = 17;

pub(crate) const VM_BUILTIN_TOUPPER: u8 = 18;

pub(crate) const VM_GL_INTO_VAR: u8 = 1;

pub(crate) const VM_GL_INTO_VAR_FILE: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecPhase {
Begin,
Main,
End,
}
rt::shown_piece!(ExecPhase);
impl std::fmt::Display for ExecPhase {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ExecPhase::Begin => f.write_str("ExecPhase.Begin"),
ExecPhase::Main => f.write_str("ExecPhase.Main"),
ExecPhase::End => f.write_str("ExecPhase.End"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VmStep {
Done,
NextRec,
NextFile,
Exit,
Err,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallFrame {
pub func_id: u32,
pub ret_pc: u32,
pub ret_bank: u8,
pub ret_reg: u32,
pub i_base: u32,
pub f_base: u32,
pub v_base: u32,
pub slot_base: u32,
pub iter_base: u32,
}
rt::shown_piece!(CallFrame);
impl std::fmt::Display for CallFrame {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CallFrame {{ func_id: {}, ret_pc: {}, ret_bank: {}, ret_reg: {}, i_base: {}, f_base: {}, v_base: {}, slot_base: {}, iter_base: {} }}", self.func_id, self.ret_pc, self.ret_bank, self.ret_reg, self.i_base, self.f_base, self.v_base, self.slot_base, self.iter_base)
}
}

#[derive(Debug)]
pub struct Vm {
pub prog: CompiledProg,
pub re_cache: RegexCache,
pub fmt_cache: FmtCache,
pub str_pool: StrPool,
pub array_pool: ArrayPool,
pub globals_arr: Vec<AwkArray>,
pub argv_arr: AwkArray,
pub environ_arr: AwkArray,
pub i_regs: Vec<i64>,
pub f_regs: Vec<f64>,
pub v_regs: Vec<Val>,
pub g_i: Vec<i64>,
pub g_f: Vec<f64>,
pub g_v: Vec<Val>,
pub frames: Vec<CallFrame>,
pub local_slots: Vec<LocalSlot>,
pub iters: Vec<ForInIter>,
pub live_rec_spans: u64,
pub rec: RecordState,
pub reader: InputReader,
pub streams: StreamTable,
pub rng: RandState,
pub sip_key: SipKey,
pub enc: Encoding,
pub posix_mode: bool,
pub safe_mode: bool,
pub phase: ExecPhase,
pub exit_code: u8,
pub exit_requested: bool,
pub fs: Bytes,
pub rs: Bytes,
pub ofs: Bytes,
pub ors: Bytes,
pub ofmt: Bytes,
pub convfmt: Bytes,
pub subsep: Bytes,
pub(crate) g_f_init: Vec<u8>,
pub(crate) local_vals: Vec<Val>,
pub(crate) nr: i64,
pub(crate) fnr: i64,
pub(crate) rstart: f64,
pub(crate) rlength: f64,
pub(crate) argc: f64,
pub(crate) nr_ov: Option<Val>,
pub(crate) fnr_ov: Option<Val>,
pub(crate) nf_ov: Option<Val>,
pub(crate) rstart_ov: Option<Val>,
pub(crate) rlength_ov: Option<Val>,
pub(crate) argc_ov: Option<Val>,
pub(crate) str_spec_ov: [Option<Val>; 7],
pub(crate) ov_mask: u8,
pub(crate) rec_span_mask: u64,
pub(crate) sip_tag: u64,
pub(crate) filename: Val,
pub(crate) argv_cursor: u64,
pub(crate) any_file_opened: bool,
pub(crate) stdin_fallback_done: bool,
pub(crate) cli_initialized: bool,
pub(crate) environ_loaded: bool,
pub(crate) environ_deleted: AwkArray,
pub(crate) safe_inputs: Vec<Bytes>,
pub(crate) fs_snap: FsSnap,
pub(crate) fs_dirty: bool,
pub(crate) scratch_a: Bytes,
pub(crate) scratch_b: Bytes,
pub(crate) scratch_c: Bytes,
pub(crate) scratch_d: Bytes,
pub(crate) fmt_args: Vec<FmtArg>,
pub(crate) split_rec: RecordState,
pub(crate) tmp_rec: RecordState,
pub(crate) rec0_clen_gen: Option<u64>,
pub(crate) rec0_clen: u64,
pub(crate) preseeded_reader: bool,
pub(crate) pending_err: Option<RuntimeError>,
}

/// Returns the character length of ready `$0`, caching unmodified borrowed UTF-8 records by
/// `rec.gen`.
/// Callers must handle `rec.rec0_val is .Some(_)` and run `vm_ensure_rec0_ready` first.
#[inline]
pub(crate) fn vm_rec0_char_len(vm: &mut Vm) -> u64 {
if matches!(vm.enc, Encoding::Single) {
return if vm.rec.is_owned {
vm.rec.owned_rec.len() as u64
} else {
vm.rec.borrow_hi - vm.rec.borrow_lo
};
}
if !vm.rec.is_owned && !vm.rec.rec0_dirty && matches!(vm.rec.rec0_val, None) {
let g: u64 = vm.rec.gen_;
if let Some(cg) = vm.rec0_clen_gen && cg == g {
return vm.rec0_clen;
}
let n: u64 = utf_char_len(&vm.reader.buf[vm.rec.borrow_lo as usize..vm.rec.borrow_hi as usize], vm.enc);
vm.rec0_clen_gen = Some(g);
vm.rec0_clen = n;
return n;
}
utf_char_len(vm_rec0_slice(&vm.rec, &*vm.reader.buf), vm.enc)
}

pub(crate) fn vm_bytes_from_str(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
if !s.is_empty() {
rt::push_bytes(&mut b, s.as_bytes());
}
b
}

pub(crate) fn vm_bytes_copy(src: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(src.len());
if !src.is_empty() {
rt::push_bytes(&mut b, src);
}
b
}

impl Vm {
pub fn new(prog: CompiledProg, re_cache: RegexCache, enc: Encoding, posix_mode: bool, safe_mode: bool, sip_key: SipKey) -> Vm {
let n_i: u64 = prog.main_n_i as u64;
let n_f: u64 = prog.main_n_f as u64;
let n_v: u64 = prog.main_n_v as u64;
let ng_i: u64 = prog.n_global_i as u64;
let ng_f: u64 = prog.n_global_f as u64;
let ng_v: u64 = prog.n_global_v as u64;
let ng_arr: u64 = prog.n_global_arr as u64;
let mut globals_arr: Vec<AwkArray> = Vec::new();
for _ in 0..ng_arr {
globals_arr.push(AwkArray::new());
}
let i_regs: Vec<i64> = vec![0; n_i as usize];
let f_regs: Vec<f64> = vec![0.0; n_f as usize];
let v_regs: Vec<Val> = vec![Val::uninit(); n_v as usize];
let g_i: Vec<i64> = vec![0; ng_i as usize];
let g_f: Vec<f64> = vec![0.0; ng_f as usize];
let g_f_init: Vec<u8> = vec![0; ng_f as usize];
let g_v: Vec<Val> = vec![Val::uninit(); ng_v as usize];
let sip_tag: u64 = awk_hash_key(b"bawk2-sip", sip_key);
let mut str_pool: StrPool = StrPool::new();
str_pool.sip_tag = sip_tag;
Vm { prog, re_cache, fmt_cache: FmtCache::new(), str_pool, array_pool: ArrayPool::new(), globals_arr, argv_arr: AwkArray::new(), environ_arr: AwkArray::new(), i_regs, f_regs, v_regs, g_i, g_f, g_f_init, g_v, frames: Vec::new(), local_slots: Vec::new(), iters: Vec::new(), live_rec_spans: 0, rec: RecordState::new(), reader: InputReader::closed(0), streams: StreamTable::new(safe_mode, posix_mode), rng: RandState::new(), sip_key, sip_tag, enc, posix_mode, safe_mode, phase: ExecPhase::Begin, exit_code: 0, exit_requested: false, fs: vm_bytes_from_str(" "), rs: vm_bytes_from_str("\n"), ofs: vm_bytes_from_str(" "), ors: vm_bytes_from_str("\n"), ofmt: vm_bytes_from_str("%.6g"), convfmt: vm_bytes_from_str("%.6g"), subsep: vm_bytes_from_str("\x1c"), local_vals: Vec::new(), nr: 0, fnr: 0, rstart: 0.0, rlength: 0.0, argc: 0.0, nr_ov: None, fnr_ov: None, nf_ov: None, rstart_ov: None, rlength_ov: None, argc_ov: None, str_spec_ov: [None, None, None, None, None, None, None], ov_mask: 0, rec_span_mask: 0, filename: Val::str_val(STR_EMPTY), argv_cursor: 1, any_file_opened: false, stdin_fallback_done: false, cli_initialized: false, environ_loaded: false, environ_deleted: AwkArray::new(), safe_inputs: Vec::new(), fs_snap: FsSnap::DefaultSpace, fs_dirty: true, scratch_a: Bytes::new(), scratch_b: Bytes::new(), scratch_c: Bytes::new(), scratch_d: Bytes::new(), fmt_args: Vec::new(), split_rec: RecordState::new(), tmp_rec: RecordState::new(), rec0_clen_gen: None, rec0_clen: 0, preseeded_reader: false, pending_err: None }
}
}

#[inline]
pub(crate) fn release_reader_borrow(vm: &mut Vm) {
vm.streams.stdout.flush_pending_borrow(&*vm.reader.buf);
if vm.prog.end_reads_rec {
vm.rec.detach_rec0(&*vm.reader.buf);
} else if !vm.rec.is_owned {
vm.rec.reset(&mut vm.str_pool);
}
}

pub(crate) fn vm_run_inner(vm: &mut Vm, code: &[Instr]) -> Result<u8, RuntimeError> {
if !matches!(vm.reader.src, ReaderSource::Closed) {
vm.preseeded_reader = true;
vm.any_file_opened = true;
}
// 1. BEGIN
vm.phase = ExecPhase::Begin;
if let Some(brule) = vm.prog.begin_rule {
let _ = vm_exec_rule(vm, code, brule.entry_pc, brule.end_pc)?;
}
// 2. Main record loop (runs if main_rule or end_rule exists and exit was not called in BEGIN)
let has_main: bool = matches!(vm.prog.main_rule, Some(_));
let has_end: bool = matches!(vm.prog.end_rule, Some(_));
if !vm.exit_requested && !vm.streams.stdout.epipe_hit && (has_main || has_end) {
vm.phase = ExecPhase::Main;
let is_win: bool = false;
let end_reads_rec: bool = vm.prog.end_reads_rec;
let use_main_loop: bool = match vm.prog.main_rule {
Some(mr) => mr.is_range || !vm_rule_is_empty(code, mr.entry_pc, mr.end_pc),
None => false,
};
if use_main_loop && let Some(mrule) = vm.prog.main_rule {
let pf_eligible: bool = !mrule.is_range && !end_reads_rec && !matches!(vm.prog.may_skip, Prefilter::Any);
let needs_nr: bool = vm.prog.needs_nr_fnr;
let pf_plan: PrefilterPlan = if pf_eligible {
build_prefilter_plan(&vm.prog.may_skip)
} else {
PrefilterPlan::Any
};
let mut erule_is_print: bool = false;
let mut erule_inc_gid: Option<u32> = None;
if pf_eligible && vm.prog.guard_equivalent && pf_plan.hit_proves_match() {
if let Some(er) = vm.prog.main_exact_rule {
erule_is_print = vm_rule_is_print_rec(code, er.entry_pc, er.end_pc);
if !erule_is_print {
let mut ee: u64 = er.end_pc as u64;
if ee > er.entry_pc as u64 && code[(ee - 1) as usize].op == OP_EXIT_PROG && code[(ee - 1) as usize].flags == 0 {
ee -= 1;
}
erule_inc_gid = vm_is_inc_fg(vm, code, er.entry_pc as u64, ee);
}
}
}
let (cm_arg, cm_sid, cm_mode): (u32, u32, u8) = if !mrule.is_range && !end_reads_rec && !pf_eligible {
vm_detect_chunk_mode(vm, code, mrule.entry_pc, mrule.end_pc)
} else {
(0, 0, 0)
};
let fs_plan: FieldStreamPlan = if cm_mode == 0 && !mrule.is_range && !end_reads_rec && !pf_eligible {
vm_detect_field_stream(vm, code, mrule.entry_pc, mrule.end_pc)
} else {
field_stream_plan_none()
};
let cm_max_c: u64 = vm_chunk_max_bytes(vm, cm_arg, cm_sid, cm_mode);
let mut pf_rs_cached: bool = false;
let mut pf_rs_byte_c: u8 = 0;
let mut pf_rs_valid_c: bool = false;
let mut pf_streak: u8 = 0;
loop {
let cm_rsl: u64 = if cm_mode != 0 {
vm.rs.len() as u64
} else {
0
};
let mut cm_batch_fallback: bool = false;
if cm_rsl == 2 && cm_mode == 8 && !vm.fs_dirty && (vm.ov_mask & 7) == 0 && !matches!(vm.reader.src, ReaderSource::Closed) {
let r0: u8 = (&vm.rs)[0];
let r1: u8 = (&vm.rs)[1];
let blen: u64 = vm.reader.buf.len() as u64;
let pos: u64 = vm.reader.pos;
if (matches!(vm.enc, Encoding::Single) || (r0 < 0x80 && r1 < 0x80)) && !vm_is_ere_meta(r0) && !vm_is_ere_meta(r1) && pos + 2 <= blen {
let mut cur: u64 = pos;
let mut last_end: u64 = pos;
let mut cnt: u64 = 0;
let lim: u64 = blen - 1;
let held_1 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_1[..];
while cur < lim {
let h: u64 = rt::bytes::find_byte(rbuf, cur, lim, r0);
if h >= lim {
break;
}
if rbuf[(h + 1) as usize] == r1 {
cnt += 1;
cur = h + 2;
last_end = cur;
} else {
cur = h + 1;
}
}
let gid: u64 = cm_arg as u64;
let cur_f: f64 = vm.g_f[gid as usize];
if cnt > 0 && vm_is_exact_i53(cur_f) && cur_f >= 0.0 && (cur_f as i64) <= I53_MAX - cnt as i64 {
vm_discard_dead_rec_spans(vm);
vm.g_f[gid as usize] = (cur_f as i64 + cnt as i64) as f64;
vm.g_f_init[gid as usize] = 1;
if needs_nr {
vm_add_skipped_nr(vm, cnt);
}
vm.reader.pos = last_end;
vm.reader.at_stream_start = false;
continue;
}
}
} else if cm_rsl == 1 && !vm.fs_dirty && (vm.ov_mask & 7) == 0 && !vm.streams.stdout.epipe_hit && !matches!(vm.reader.src, ReaderSource::Closed) {
let rs_c: u8 = (&vm.rs)[0];
let is_single: bool = matches!(vm.enc, Encoding::Single);
let ok_c: bool = if cm_mode <= 3 {
rs_c == b'\n' && vm.ors.len() == 1 && (&vm.ors)[0] == b'\n'
} else if cm_mode == 4 {
vm.ors.len() == 1 && (&vm.ors)[0] == rs_c
} else if cm_mode <= 6 {
(is_single || rs_c < 0x80) && vm.ors.len() == 1 && (&vm.ors)[0] == rs_c && !((rs_c >= b'A' && rs_c <= b'Z') || (rs_c >= b'a' && rs_c <= b'z'))
} else if cm_mode == 7 {
is_single || rs_c < 0x80
} else if cm_mode == 8 {
true
} else {
rs_c == b'\n' && (matches!(vm.fs_snap, FsSnap::DefaultSpace) || matches!(vm.fs_snap, FsSnap::SingleByte(..)))
};
let blen: u64 = vm.reader.buf.len() as u64;
let pos: u64 = vm.reader.pos;
let max_c: u64 = cm_max_c;
if ok_c && pos < blen && blen - pos <= max_c {
if let Some(last_rs) = vm_rfind_byte(&*vm.reader.buf, pos, blen, rs_c) {
let chunk_end: u64 = last_rs + 1;
let clen: u64 = chunk_end - pos;
let held_2 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_2[..];
// ASCII rs_c keeps split multi-byte UTF-8 after chunk_end; drain non-ASCII chunks in one batch.
if !is_single && cm_mode >= 5 && cm_mode <= 7 && !rt::bytes::is_ascii(&rbuf[pos as usize..chunk_end as usize]) {
cm_batch_fallback = true;
} else if cm_mode >= 7 {
let lines: u64 = if cm_mode != 9 || needs_nr {
vm_count_byte_in(rbuf, pos, chunk_end, rs_c)
} else {
0
};
let add: u64 = if cm_mode == 7 {
clen - lines
} else if cm_mode == 8 {
lines
} else {
vm_count_nonempty_lines(rbuf, pos, chunk_end, matches!(vm.fs_snap, FsSnap::DefaultSpace))
};
let gid: u64 = cm_arg as u64;
let cur_f: f64 = vm.g_f[gid as usize];
if vm_is_exact_i53(cur_f) && cur_f >= 0.0 && add <= I53_MAX as u64 && (cur_f as i64) <= I53_MAX - add as i64 {
vm_discard_dead_rec_spans(vm);
if cm_mode != 9 || add > 0 {
vm.g_f[gid as usize] = (cur_f as i64 + add as i64) as f64;
vm.g_f_init[gid as usize] = 1;
}
if needs_nr {
vm_add_skipped_nr(vm, lines);
}
vm.reader.pos = chunk_end;
vm.reader.at_stream_start = false;
continue;
}
cm_batch_fallback = true;
} else {
vm_discard_dead_rec_spans(vm);
if needs_nr {
{ let skipped = vm_count_byte_in(rbuf, pos, chunk_end, rs_c); vm_add_skipped_nr(vm, skipped) };
}
if cm_mode == 4 {
{ let reader_id = vm.reader.id; let buf_gen = vm.reader.buf_gen; vm.streams.queue_borrowed_stdout(reader_id, buf_gen, pos, clen, rbuf) }?;
} else if cm_mode >= 5 {
vm.scratch_d.clear();
rt::push_bytes(&mut vm.scratch_d, &rbuf[pos as usize..chunk_end as usize]);
let ds = &mut vm.scratch_d[..clen as usize];
utf_ascii_case_inplace(ds, cm_mode == 6);
vm.streams.write_stdout_bytes(&vm.scratch_d[..clen as usize], rbuf)?;
} else {
let h: RegexHandle = vm.prog.regex_handles[cm_arg as u64 as usize];
let repl = const_str_slice(&vm.prog.str_blob, &vm.prog.str_spans, StrId { raw: cm_sid });
let wr: Option<u64> = if cm_mode == 2 {
vm_sub_chunk_into(&mut vm.re_cache, h, repl, &rbuf[pos as usize..chunk_end as usize], &mut vm.scratch_d)
} else {
ere_gsub_chunk_into(&vm.re_cache, h, repl, &rbuf[pos as usize..chunk_end as usize], &mut vm.scratch_d)
};
match wr {
None => { let reader_id = vm.reader.id; let buf_gen = vm.reader.buf_gen; vm.streams.queue_borrowed_stdout(reader_id, buf_gen, pos, clen, rbuf) }?,
Some(wlen) => vm.streams.write_stdout_bytes(&vm.scratch_d[..wlen as usize], rbuf)?,
}
}
vm.reader.pos = chunk_end;
vm.reader.at_stream_start = false;
if vm.streams.stdout.epipe_hit {
break;
}
continue;
}
}
}
} else if vm_fs_applies(vm, fs_plan) && !vm.fs_dirty && (vm.ov_mask & 7) == 0 && !vm.streams.stdout.epipe_hit && !matches!(vm.reader.src, ReaderSource::Closed) {
let blen: u64 = vm.reader.buf.len() as u64;
let pos: u64 = vm.reader.pos;
if pos < blen && blen - pos <= 1_048_576 {
if let Some(last_rs) = vm_rfind_byte(&*vm.reader.buf, pos, blen, b'\n') {
vm_discard_dead_rec_spans(vm);
let st: u8 = vm_run_field_stream(vm, fs_plan, pos, last_rs + 1, needs_nr);
if st == 1 || vm.streams.stdout.epipe_hit {
break;
}
if st == 2 {
return Err(vm_take_pending_err(vm));
}
continue;
}
}
}
vm_discard_dead_rec_spans(vm);
let rs_is_one: bool = vm.rs.len() == 1;
let rs_b: u8 = if rs_is_one {
(&vm.rs)[0]
} else {
0
};
let mut pf_active: bool = false;
if pf_eligible && rs_is_one {
if !pf_rs_cached || pf_rs_byte_c != rs_b {
pf_rs_cached = true;
pf_rs_byte_c = rs_b;
pf_rs_valid_c = vm_prefilter_valid_for_rs(&vm.prog.may_skip, rs_b);
}
pf_active = pf_rs_valid_c;
}
let mut hit_status: u8 = 0;
let mut got_fast: bool = false;
let reader_open: bool = !matches!(vm.reader.src, ReaderSource::Closed);
if rs_is_one && reader_open {
if pf_active && erule_is_print && !vm.streams.stdout.epipe_hit && vm.ors.len() == 1 && (&vm.ors)[0] == rs_b {
let blen: u64 = vm.reader.buf.len() as u64;
let held_3 = std::rc::Rc::clone(&vm.reader.buf);
let rbuf = &held_3[..];
let vrs: U8x32 = U8x32::splat(rs_b);
let mut epipe: bool = false;
while vm.reader.pos < blen {
let cur_pos: u64 = vm.reader.pos;
match pf_plan.first_hit(rbuf, cur_pos) {
Some(hit) => {
let rec_start: u64 = match vm_rfind_byte(rbuf, cur_pos, hit, rs_b) {
Some(rs_pos) => rs_pos + 1,
None => cur_pos,
};
let nl_pos: u64 = if blen - hit >= 64 {
let m0: u64 = vm_mask64(rbuf, hit, vrs);
if m0 != 0 {
hit + m0.trailing_zeros() as u64
} else if blen - hit >= 128 {
let m1: u64 = vm_mask64(rbuf, hit + 64, vrs);
if m1 != 0 {
hit + 64 + m1.trailing_zeros() as u64
} else {
rt::bytes::find_byte(rbuf, hit + 128, blen, rs_b)
}
} else {
rt::bytes::find_byte(rbuf, hit + 64, blen, rs_b)
}
} else {
rt::bytes::find_byte(rbuf, hit, blen, rs_b)
};
if nl_pos >= blen {
if rec_start > cur_pos {
if needs_nr {
{ let skipped = vm_count_byte_in(rbuf, cur_pos, rec_start, rs_b); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = rec_start;
vm.reader.at_stream_start = false;
}
break;
}
if needs_nr {
let skipped: u64 = if rec_start > cur_pos {
vm_count_byte_in(rbuf, cur_pos, rec_start, rs_b)
} else {
0
};
vm_add_skipped_nr(vm, skipped + 1);
}
vm.reader.pos = nl_pos + 1;
vm.reader.at_stream_start = false;
let st: u8 = queue_borrowed_rec(vm, rec_start, (nl_pos - rec_start) + 1);
if st == 1 {
epipe = true;
break;
}
if st == 2 {
return Err(vm_take_pending_err(vm));
}
},
None => {
if vm.reader.eof {
if needs_nr {
let mut sk: u64 = vm_count_byte_in(rbuf, cur_pos, blen, rs_b);
if rbuf[(blen - 1) as usize] != rs_b {
sk += 1;
}
vm_add_skipped_nr(vm, sk);
}
vm.reader.pos = blen;
vm.reader.at_stream_start = false;
} else if let Some(last_rs) = vm_rfind_byte(rbuf, cur_pos, blen, rs_b) {
let skip_end: u64 = last_rs + 1;
if needs_nr {
{ let skipped = vm_count_byte_in(rbuf, cur_pos, skip_end, rs_b); vm_add_skipped_nr(vm, skipped) };
}
vm.reader.pos = skip_end;
vm.reader.at_stream_start = false;
}
break;
},
}
}
if epipe {
break;
}
} else if pf_active {
let counted: bool = matches!(erule_inc_gid, Some(gid) if (vm.ov_mask & 7) == 0 && (gid as u64) < vm.g_f.len() as u64 && vm_pf_count_buffered(vm, &pf_plan, rs_b, gid as u64, needs_nr));
if !counted && pf_streak < 32 {
let p0: u64 = vm.reader.pos;
hit_status = vm_prefilter_skip_buffered(vm, &pf_plan, rs_b, needs_nr);
pf_streak = if hit_status != 0 && vm.reader.pos == p0 {
pf_streak + 1
} else {
0
};
}
}
if (!pf_active || pf_streak >= 32 || hit_status != 0) && !vm.fs_dirty && vm_fs_snap_eq(vm.rec.saved_fs, vm.fs_snap) {
if let Some((lo, hi)) = take_delimited_for(&mut vm.reader, rs_b, false) {
{ let fs_snap = vm.fs_snap; accept_borrowed_record_fast(&mut vm.rec, &mut vm.str_pool, lo, hi, fs_snap) };
got_fast = true;
}
}
}
let pf_bypass: bool = pf_active && pf_streak >= 32 && got_fast;
if !got_fast {
pf_streak = 0;
release_reader_borrow(vm);
if !vm_read_main_record(vm, false)? {
break;
}
}
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
if (vm.ov_mask & 7) != 0 {
vm_clear_rec_ovs(vm);
}
let mut exact_rule: Option<RuleEntry> = None;
if pf_active && !pf_bypass {
if hit_status != 2 {
let r0 = vm_rec0_slice(&vm.rec, &*vm.reader.buf);
let matched: bool = if hit_status == 1 && got_fast {
pf_plan.matches_rec_rest(r0)
} else {
pf_plan.matches_rec(r0)
};
if !matched {
continue;
}
}
if vm.prog.guard_equivalent {
if erule_is_print && !vm.streams.stdout.epipe_hit && !vm.rec.is_owned && !vm.rec.rec0_dirty {
let rbuf = &vm.reader.buf[..];
let hi: u64 = vm.rec.borrow_hi;
let ors_v = &vm.ors[..];
if ors_v.len() == 1 && hi < rbuf.len() as u64 && rbuf[hi as usize] == ors_v[0] {
let lo: u64 = vm.rec.borrow_lo;
let st: u8 = queue_borrowed_rec(vm, lo, (hi - lo) + 1);
if st == 1 {
break;
}
if st == 2 {
return Err(vm_take_pending_err(vm));
}
continue;
}
}
exact_rule = vm.prog.main_exact_rule;
}
}
let step: VmStep = if let Some(erule) = exact_rule {
vm_exec_rule(vm, code, erule.entry_pc, erule.end_pc)?
} else {
let fs_oversized: bool = vm.reader.pos < vm.reader.buf.len() as u64 && vm.reader.buf.len() as u64 - vm.reader.pos > 1_048_576;
let can_batch: bool = (!pf_eligible || pf_bypass) && (cm_mode == 0 || cm_batch_fallback) && (!vm_fs_applies(vm, fs_plan) || fs_oversized) && !vm.fs_dirty && vm.rs.len() == 1 && !matches!(vm.reader.src, ReaderSource::Closed) && vm_fs_snap_eq(vm.rec.saved_fs, vm.fs_snap);
if can_batch {
if pf_bypass {
pf_streak = 0;
}
{ let rs_byte = (&vm.rs)[0]; vm_exec_rule_batch(vm, code, mrule.entry_pc, mrule.end_pc, true, rs_byte) }?
} else {
vm_exec_rule(vm, code, mrule.entry_pc, mrule.end_pc)?
}
};
if matches!(step, VmStep::Exit) || vm.streams.stdout.epipe_hit {
break;
}
if matches!(step, VmStep::NextFile) {
vm_discard_dead_rec_spans(vm);
release_reader_borrow(vm);
vm.reader.reset_source(ReaderSource::Closed);
if vm.preseeded_reader && !vm.cli_initialized {
break;
}
}
}
} else {
// `END`-only or empty-main program still drains all input files (and processes `ARGV` assignments).
let drain_needs_nr: bool = vm.prog.needs_nr_fnr;
loop {
vm_discard_dead_rec_spans(vm);
if !end_reads_rec && vm.rs.len() == 1 && !matches!(vm.reader.src, ReaderSource::Closed) {
if { let rs_b = vm.rs[0]; vm_skip_buffered_records(vm, rs_b, drain_needs_nr) } {
continue;
}
}
let got_fast: bool = if !vm.fs_dirty && vm.rs.len() == 1 && !matches!(vm.reader.src, ReaderSource::Closed) && vm_fs_snap_eq(vm.rec.saved_fs, vm.fs_snap) {
match { let sep = vm.rs[0]; take_delimited_for(&mut vm.reader, sep, false) } {
Some((lo, hi)) => {
{ let fs_snap = vm.fs_snap; accept_borrowed_record_fast(&mut vm.rec, &mut vm.str_pool, lo, hi, fs_snap) };
true
},
None => false,
}
} else {
false
};
if !got_fast {
release_reader_borrow(vm);
if !vm_read_main_record(vm, false)? {
break;
}
}
vm.nr = vm_wrap_add(vm.nr, 1);
vm.fnr = vm_wrap_add(vm.fnr, 1);
if (vm.ov_mask & 7) != 0 {
vm_clear_rec_ovs(vm);
}
}
}
vm.before_record_clobber(end_reads_rec)?;
}
// 3. END
if !vm.streams.stdout.epipe_hit && let Some(end_rule) = vm.prog.end_rule {
vm.phase = ExecPhase::End;
vm.exit_requested = false;
let _ = vm_exec_rule(vm, code, end_rule.entry_pc, end_rule.end_pc)?;
}
vm_clear_top_vregs(vm);
vm.streams.flush_all(&*vm.reader.buf)?;
if vm.streams.stdout.epipe_hit {
return Ok(2);
}
if vm.streams.stdout.io_err_hit && vm.exit_code == 0 {
return Ok(2);
}
Ok(vm.exit_code)
}

impl Vm {
/// Executes the compiled program (`BEGIN`, main record loop, `END`), unwinding all frames and
/// `for-in` iterators cleanly even on `RuntimeError`.
pub fn run(&mut self) -> Result<u8, RuntimeError> {
let code_vec: Vec<Instr> = std::mem::replace(&mut self.prog.code, Vec::new());
let res: Result<u8, RuntimeError> = match 'try_6: {
Ok(Ok(match vm_run_inner(self, &code_vec) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let _ = std::mem::replace(&mut self.prog.code, code_vec);
match res {
Ok(code) => Ok(code),
Err(e) => {
vm_unwind_all(self);
vm_clear_top_vregs(self);
let _ = self.streams.flush_all(&*self.reader.buf).ok();
Err(e)
},
}
}
}

impl Vm {
/// Releases all linear resources held by `vm`.
pub fn close(self) {
let Vm { reader, streams, .. } = self;
reader.close();
streams.close_all();
}
}
