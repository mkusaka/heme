//! `apps/bawk2/ir.blood`.
use crate::*;

pub const OP_COUNT: u32 = 68;

pub const WIDE_OPERAND: u16 = 0xffff;

pub const NO_RET_REG: u32 = 0xffff_ffff;

pub const BANK_I: u8 = 0;

pub const BANK_F: u8 = 1;

pub const BANK_V: u8 = 2;

pub(crate) const LOAD_TAKE: u8 = 0x10;

/// `LdSpec` flag honored for `SUBSEP` only: read assignment-time stringified bytes (used by
/// `a[i, j]`); other string specials ignore it and fall through to `vm_get_special_val`.
pub(crate) const LD_SPEC_RAW_STR: u8 = 0x20;

pub const ARG_KIND_IREG: u8 = 0;

pub const ARG_KIND_FREG: u8 = 1;

pub const ARG_KIND_VREG: u8 = 2;

pub const ARG_KIND_GLOBAL: u8 = 3;

pub const ARG_KIND_LOCAL: u8 = 4;

pub const ARG_KIND_ARGV: u8 = 5;

pub const ARG_KIND_ENVIRON: u8 = 6;

/// Exact 68 general bytecode opcodes (zero benchmark-specific opcodes).
/// `10` moves/consts + `6` conv/pin + `9` arith + `6` str/cmp + `6` ctrl
/// + `6` var/spec + `7` field/rec + `7` array + `3` for-in + `8` regex/io/builtin = `68`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
// Moves & constants (10)
Nop,
ConstI,
ConstF,
ConstS,
ConstU,
MovI,
MovF,
MovV,
I2F,
F2I,
// Conversions & pinning (6)
V2I,
V2F,
I2V,
F2V,
ToStr,
PinV,
// Arithmetic (9)
AddI,
SubI,
MulI,
DivModF,
AddF,
SubF,
MulF,
NegF,
PowF,
// Strings & comparisons (6)
ConcatAppend,
ConcatTake,
CmpI,
CmpF,
CmpV,
CmpFieldNum,
// Control flow & pure numeric loop entry (6)
Jmp,
JmpTrue,
JmpFalse,
EnterNumLoop,
CallFn,
Ret,
// Globals, locals, specials (6)
LdG,
StG,
LdL,
StL,
LdSpec,
StSpec,
// Fields & records (7)
LdFldV,
LdFldNum,
StFld,
IncFld,
NextRec,
NextFile,
ExitProg,
// Arrays (7)
ArrLd,
ArrSt,
ArrAdd,
ArrIn,
ArrDel,
ArrDelAll,
ArrLen,
// For-in (3)
ForInBeg,
ForInNext,
ForInEnd,
// Regex, I/O, builtins (8)
MatchConst,
MatchDyn,
SubOp,
PrintRec,
PrintArgs,
PrintFmt,
Getline,
CallBuiltin,
}
rt::shown_piece!(Op);
impl std::fmt::Display for Op {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Op::Nop => f.write_str("Op.Nop"),
Op::ConstI => f.write_str("Op.ConstI"),
Op::ConstF => f.write_str("Op.ConstF"),
Op::ConstS => f.write_str("Op.ConstS"),
Op::ConstU => f.write_str("Op.ConstU"),
Op::MovI => f.write_str("Op.MovI"),
Op::MovF => f.write_str("Op.MovF"),
Op::MovV => f.write_str("Op.MovV"),
Op::I2F => f.write_str("Op.I2F"),
Op::F2I => f.write_str("Op.F2I"),
Op::V2I => f.write_str("Op.V2I"),
Op::V2F => f.write_str("Op.V2F"),
Op::I2V => f.write_str("Op.I2V"),
Op::F2V => f.write_str("Op.F2V"),
Op::ToStr => f.write_str("Op.ToStr"),
Op::PinV => f.write_str("Op.PinV"),
Op::AddI => f.write_str("Op.AddI"),
Op::SubI => f.write_str("Op.SubI"),
Op::MulI => f.write_str("Op.MulI"),
Op::DivModF => f.write_str("Op.DivModF"),
Op::AddF => f.write_str("Op.AddF"),
Op::SubF => f.write_str("Op.SubF"),
Op::MulF => f.write_str("Op.MulF"),
Op::NegF => f.write_str("Op.NegF"),
Op::PowF => f.write_str("Op.PowF"),
Op::ConcatAppend => f.write_str("Op.ConcatAppend"),
Op::ConcatTake => f.write_str("Op.ConcatTake"),
Op::CmpI => f.write_str("Op.CmpI"),
Op::CmpF => f.write_str("Op.CmpF"),
Op::CmpV => f.write_str("Op.CmpV"),
Op::CmpFieldNum => f.write_str("Op.CmpFieldNum"),
Op::Jmp => f.write_str("Op.Jmp"),
Op::JmpTrue => f.write_str("Op.JmpTrue"),
Op::JmpFalse => f.write_str("Op.JmpFalse"),
Op::EnterNumLoop => f.write_str("Op.EnterNumLoop"),
Op::CallFn => f.write_str("Op.CallFn"),
Op::Ret => f.write_str("Op.Ret"),
Op::LdG => f.write_str("Op.LdG"),
Op::StG => f.write_str("Op.StG"),
Op::LdL => f.write_str("Op.LdL"),
Op::StL => f.write_str("Op.StL"),
Op::LdSpec => f.write_str("Op.LdSpec"),
Op::StSpec => f.write_str("Op.StSpec"),
Op::LdFldV => f.write_str("Op.LdFldV"),
Op::LdFldNum => f.write_str("Op.LdFldNum"),
Op::StFld => f.write_str("Op.StFld"),
Op::IncFld => f.write_str("Op.IncFld"),
Op::NextRec => f.write_str("Op.NextRec"),
Op::NextFile => f.write_str("Op.NextFile"),
Op::ExitProg => f.write_str("Op.ExitProg"),
Op::ArrLd => f.write_str("Op.ArrLd"),
Op::ArrSt => f.write_str("Op.ArrSt"),
Op::ArrAdd => f.write_str("Op.ArrAdd"),
Op::ArrIn => f.write_str("Op.ArrIn"),
Op::ArrDel => f.write_str("Op.ArrDel"),
Op::ArrDelAll => f.write_str("Op.ArrDelAll"),
Op::ArrLen => f.write_str("Op.ArrLen"),
Op::ForInBeg => f.write_str("Op.ForInBeg"),
Op::ForInNext => f.write_str("Op.ForInNext"),
Op::ForInEnd => f.write_str("Op.ForInEnd"),
Op::MatchConst => f.write_str("Op.MatchConst"),
Op::MatchDyn => f.write_str("Op.MatchDyn"),
Op::SubOp => f.write_str("Op.SubOp"),
Op::PrintRec => f.write_str("Op.PrintRec"),
Op::PrintArgs => f.write_str("Op.PrintArgs"),
Op::PrintFmt => f.write_str("Op.PrintFmt"),
Op::Getline => f.write_str("Op.Getline"),
Op::CallBuiltin => f.write_str("Op.CallBuiltin"),
}
}
}

/// 8-byte compact bytecode instruction (`op = Op.bytecode_tag()`).
/// For `Jmp`/`JmpTrue`/`JmpFalse`, `(a, b)` pack a signed `i32` PC target directly.
/// For any other `dst`/`a`/`b` operand exceeding `65534`, sentinel `0xffff` looks up `wide_operands`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Instr {
pub op: u8,
pub flags: u8,
pub dst: u16,
pub a: u16,
pub b: u16,
}

#[inline]
pub fn encode_jump_target(target: i32) -> (u16, u16) {
let bits: u32 = target as u32;
((bits & 0xffff) as u16, (bits >> 16) as u16)
}

#[inline]
pub fn decode_jump_target(a: u16, b: u16) -> i32 {
(a as u32 | ((b as u32) << 16)) as i32
}

/// Overflow operand entry sorted by `(pc, operand_slot)` where `0 = dst`, `1 = a`, `2 = b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WideEntry {
pub pc: u32,
pub operand_slot: u8,
pub val: u32,
}
rt::shown_piece!(WideEntry);
impl std::fmt::Display for WideEntry {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "WideEntry {{ pc: {}, operand_slot: {}, val: {} }}", self.pc, self.operand_slot, self.val)
}
}

/// Call-argument descriptor using a direct `u32` slot width (never overflows `u16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallArgDesc {
pub arg_kind: u8,
pub bank_or_root_tag: u8,
pub aux: u16,
pub slot: u32,
}
rt::shown_piece!(CallArgDesc);
impl std::fmt::Display for CallArgDesc {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CallArgDesc {{ arg_kind: {}, bank_or_root_tag: {}, aux: {}, slot: {} }}", self.arg_kind, self.bank_or_root_tag, self.aux, self.slot)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallSite {
pub aux_off: u32,
pub argc: u32,
pub ret_bank: u8,
pub ret_reg: u32,
}
rt::shown_piece!(CallSite);
impl std::fmt::Display for CallSite {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CallSite {{ aux_off: {}, argc: {}, ret_bank: {}, ret_reg: {} }}", self.aux_off, self.argc, self.ret_bank, self.ret_reg)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumOp {
AddI,
SubI,
MulI,
AddF,
SubF,
MulF,
DivF,
ModF,
NegF,
I2F,
F2I,
MovI,
MovF,
CmpI,
CmpF,
CmpJmpI,
CmpJmpF,
Jmp,
JmpTrue,
JmpFalse,
Exit,
}
rt::shown_piece!(NumOp);
impl std::fmt::Display for NumOp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
NumOp::AddI => f.write_str("NumOp.AddI"),
NumOp::SubI => f.write_str("NumOp.SubI"),
NumOp::MulI => f.write_str("NumOp.MulI"),
NumOp::AddF => f.write_str("NumOp.AddF"),
NumOp::SubF => f.write_str("NumOp.SubF"),
NumOp::MulF => f.write_str("NumOp.MulF"),
NumOp::DivF => f.write_str("NumOp.DivF"),
NumOp::ModF => f.write_str("NumOp.ModF"),
NumOp::NegF => f.write_str("NumOp.NegF"),
NumOp::I2F => f.write_str("NumOp.I2F"),
NumOp::F2I => f.write_str("NumOp.F2I"),
NumOp::MovI => f.write_str("NumOp.MovI"),
NumOp::MovF => f.write_str("NumOp.MovF"),
NumOp::CmpI => f.write_str("NumOp.CmpI"),
NumOp::CmpF => f.write_str("NumOp.CmpF"),
NumOp::CmpJmpI => f.write_str("NumOp.CmpJmpI"),
NumOp::CmpJmpF => f.write_str("NumOp.CmpJmpF"),
NumOp::Jmp => f.write_str("NumOp.Jmp"),
NumOp::JmpTrue => f.write_str("NumOp.JmpTrue"),
NumOp::JmpFalse => f.write_str("NumOp.JmpFalse"),
NumOp::Exit => f.write_str("NumOp.Exit"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeoptLive {
pub is_int: bool,
pub src_reg: u8,
pub dst_freg: u32,
}
rt::shown_piece!(DeoptLive);
impl std::fmt::Display for DeoptLive {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DeoptLive {{ is_int: {}, src_reg: {}, dst_freg: {} }}", self.is_int, self.src_reg, self.dst_freg)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeoptPoint {
pub loop_pc: u32,
pub target_main_pc: u32,
pub live_map_off: u32,
pub live_map_len: u16,
}
rt::shown_piece!(DeoptPoint);
impl std::fmt::Display for DeoptPoint {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DeoptPoint {{ loop_pc: {}, target_main_pc: {}, live_map_off: {}, live_map_len: {} }}", self.loop_pc, self.target_main_pc, self.live_map_off, self.live_map_len)
}
}

#[derive(Debug)]
pub struct NumLoopPlan {
pub n_i: u8,
pub n_f: u8,
pub map_i: Vec<(u8, u32)>,
pub map_f: Vec<(u8, u32)>,
pub code: Vec<Instr>,
pub deopt_entries: Vec<DeoptPoint>,
pub deopt_lives: Vec<DeoptLive>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForInIter {
pub arr: VarRoot,
pub cursor: u64,
pub limit: u64,
pub clear_epoch: u64,
}
rt::shown_piece!(ForInIter);
impl std::fmt::Display for ForInIter {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ForInIter {{ arr: {}, cursor: {}, limit: {}, clear_epoch: {} }}", self.arr, self.cursor, self.limit, self.clear_epoch)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleEntry {
pub entry_pc: u32,
pub end_pc: u32,
pub has_action: bool,
pub is_range: bool,
}
rt::shown_piece!(RuleEntry);
impl std::fmt::Display for RuleEntry {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RuleEntry {{ entry_pc: {}, end_pc: {}, has_action: {}, is_range: {} }}", self.entry_pc, self.end_pc, self.has_action, self.is_range)
}
}

#[derive(Debug)]
pub struct FnMeta {
pub name: Str,
pub entry_pc: u32,
pub end_pc: u32,
pub n_i: u32,
pub n_f: u32,
pub n_v: u32,
pub n_params: u32,
pub n_local_slots: u32,
pub effects: EffectMask,
}

#[derive(Debug)]
pub struct CompiledProg {
pub code: Vec<Instr>,
pub wide_operands: Vec<WideEntry>,
pub call_sites: Vec<CallSite>,
pub call_args: Vec<CallArgDesc>,
pub aux: Vec<u32>,
pub i_consts: Vec<i64>,
pub f_consts: Vec<f64>,
pub str_blob: Bytes,
pub str_spans: Vec<ByteSpan>,
pub fmt_plans: Vec<FmtPlan>,
pub regex_handles: Vec<RegexHandle>,
pub num_loops: Vec<NumLoopPlan>,
pub funcs: Vec<FnMeta>,
pub global_names: Vec<Str>,
pub global_arr_slot: Vec<u32>,
pub global_f_slot: Vec<u32>,
pub n_global_i: u32,
pub n_global_f: u32,
pub n_global_v: u32,
pub n_global_arr: u32,
pub main_n_i: u32,
pub main_n_f: u32,
pub main_n_v: u32,
pub begin_rule: Option<RuleEntry>,
pub main_rule: Option<RuleEntry>,
pub main_exact_rule: Option<RuleEntry>,
pub end_rule: Option<RuleEntry>,
pub may_skip: Prefilter,
pub guard_equivalent: bool,
pub needs_nr_fnr: bool,
pub end_reads_rec: bool,
pub main_effects: EffectMask,
pub main_writes_specials: u16,
pub main_max_field: u32,
pub default_subsep_const: u32,
}

impl CompiledProg {
/// Creates an empty `CompiledProg` with const string slot `0` reserved for `""`.
pub fn new() -> CompiledProg {
CompiledProg { code: Vec::new(), wide_operands: Vec::new(), call_sites: Vec::new(), call_args: Vec::new(), aux: Vec::new(), i_consts: Vec::new(), f_consts: Vec::new(), str_blob: Bytes::new(), str_spans: vec![ByteSpan { off: 0, len: 0 }], fmt_plans: Vec::new(), regex_handles: Vec::new(), num_loops: Vec::new(), funcs: Vec::new(), global_names: Vec::new(), global_arr_slot: Vec::new(), global_f_slot: Vec::new(), n_global_i: 0, n_global_f: 0, n_global_v: 0, n_global_arr: 0, main_n_i: 0, main_n_f: 0, main_n_v: 0, begin_rule: None, main_rule: None, main_exact_rule: None, end_rule: None, may_skip: Prefilter::Any, guard_equivalent: false, needs_nr_fnr: false, end_reads_rec: false, main_effects: EffectMask::empty(), main_writes_specials: 0, main_max_field: 0, default_subsep_const: 0 }
}
}

impl CompiledProg {
/// Appends a constant string to `p.str_blob` and returns its const index (`0` = `""`).
pub fn add_const_str(&mut self, bytes: &[u8]) -> Result<u32, CompileError> {
if bytes.is_empty() {
return Ok(0);
}
let off: u64 = self.str_blob.len() as u64;
if bytes.len() > 0x7fff_fffe || off > 0x7fff_fffe - bytes.len() as u64 || self.str_spans.len() >= 0x7fff_fffe {
return Err(CompileError { line: 0, msg: Str::lit("constant string table limit exceeded"), safe: false });
}
rt::push_bytes(&mut self.str_blob, bytes);
let idx: u32 = self.str_spans.len() as u64 as u32;
self.str_spans.push(ByteSpan { off: off as u32, len: bytes.len() as u64 as u32 });
Ok(idx)
}
}

impl CompiledProg {
/// Resolves a `u16` operand; sentinel `0xffff` binary-searches `wide_operands` for `(pc, operand_slot)`.
pub fn resolve_wide(&self, pc: u32, operand_slot: u8, raw: u16) -> u32 {
if raw != WIDE_OPERAND {
return raw as u32;
}
let mut lo: u64 = 0;
let mut hi: u64 = self.wide_operands.len() as u64;
while lo < hi {
let mid: u64 = lo + ((hi - lo) >> 1);
let e: WideEntry = self.wide_operands[mid as usize];
if e.pc == pc && e.operand_slot == operand_slot {
return e.val;
}
if e.pc < pc || (e.pc == pc && e.operand_slot < operand_slot) {
lo = mid + 1;
} else {
hi = mid;
}
}
0
}
}
