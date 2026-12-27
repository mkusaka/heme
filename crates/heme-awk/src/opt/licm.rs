//! `apps/bawk2/opt/licm.blood`.
use crate::*;

// ─── Pass 6: Pure-Only LICM ──────────────────────────────────────────────────
pub(crate) fn licm_is_pure_num_op(kind: IrKind) -> bool {
match kind {
IrKind::Nop | IrKind::Label | IrKind::ConstI | IrKind::ConstF | IrKind::MovI | IrKind::MovF | IrKind::MovV | IrKind::I2F | IrKind::F2I | IrKind::V2I | IrKind::V2F | IrKind::I2V | IrKind::F2V | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::NegF | IrKind::DivModF | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV | IrKind::LdG | IrKind::StG | IrKind::LdL | IrKind::StL | IrKind::Jmp | IrKind::JmpTrue | IrKind::JmpFalse => true,
_ => false,
}
}

pub(crate) fn pass6_licm_func(ctx: &mut OptCtx, fi: u64) {
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
if n < 4 {
return;
}
let n_labels: u64 = ctx.funcs[fi as usize].n_labels as u64;
let ni: u64 = ctx.funcs[fi as usize].n_i as u64;
let nf: u64 = ctx.funcs[fi as usize].n_f as u64;
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let mut done_hdr: Vec<bool> = vec![false; n_labels as usize];
let mut lbl_pos: Vec<u64> = vec![0; n_labels as usize];
let mut scratch_init: bool = false;
let mut def_cnt_i: Vec<u32> = Vec::new();
let mut def_cnt_f: Vec<u32> = Vec::new();
let mut def_cnt_v: Vec<u32> = Vec::new();
let mut first_def_i: Vec<u64> = Vec::new();
let mut first_def_f: Vec<u64> = Vec::new();
let mut loop_writes_i: Vec<bool> = Vec::new();
let mut loop_writes_f: Vec<bool> = Vec::new();
let mut hoisted: Vec<IrInst> = Vec::new();
let mut body: Vec<IrInst> = Vec::new();
let mut rounds: u64 = 0;
while rounds < 64 {
rounds += 1;
for k in 0..n_labels {
lbl_pos[k as usize] = 0;
}
for i in 0..n {
if matches!(ctx.funcs[fi as usize].insts[i as usize].kind, IrKind::Label) {
lbl_pos[ctx.funcs[fi as usize].insts[i as usize].dst as u64 as usize] = i;
}
}
// Find the innermost single-entry backward jump not yet processed.
let mut best_h: u64 = 0;
let mut best_l: u64 = 0;
let mut best_lbl: u32 = 0;
let mut found: bool = false;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
let hp: u64 = lbl_pos[ins.a as u64 as usize];
if hp < i && !done_hdr[ins.a as u64 as usize] {
if !found || (i - hp) < (best_l - best_h) {
best_h = hp;
best_l = i;
best_lbl = ins.a;
found = true;
}
}
}
}
if !found {
return;
}
done_hdr[best_lbl as u64 as usize] = true;
// Verify single-entry loop: no jump outside `best_h..=best_l` targets a label inside `(best_h+1)..=best_l`.
let mut reducible: bool = true;
for i in 0..n {
if i >= best_h && i <= best_l {
continue;
}
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
let tp: u64 = lbl_pos[ins.a as u64 as usize];
if (tp > best_h && tp <= best_l) || (i > best_l && tp == best_h) {
reducible = false;
break;
}
}
}
if !reducible {
continue;
}
if !scratch_init {
def_cnt_i = vec![0; ni as usize];
def_cnt_f = vec![0; nf as usize];
def_cnt_v = vec![0; nv as usize];
first_def_i = vec![n; ni as usize];
first_def_f = vec![n; nf as usize];
loop_writes_i = vec![false; ni as usize];
loop_writes_f = vec![false; nf as usize];
scratch_init = true;
} else {
for k in 0..ni {
def_cnt_i[k as usize] = 0;
first_def_i[k as usize] = n;
loop_writes_i[k as usize] = false;
}
for k in 0..nf {
def_cnt_f[k as usize] = 0;
first_def_f[k as usize] = n;
loop_writes_f[k as usize] = false;
}
for k in 0..nv {
def_cnt_v[k as usize] = 0;
}
}
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I {
def_cnt_i[dr as u64 as usize] = def_cnt_i[dr as u64 as usize] + 1;
if i < first_def_i[dr as u64 as usize] {
first_def_i[dr as u64 as usize] = i;
}
} else if db == BANK_F {
def_cnt_f[dr as u64 as usize] = def_cnt_f[dr as u64 as usize] + 1;
if i < first_def_f[dr as u64 as usize] {
first_def_f[dr as u64 as usize] = i;
}
} else if db == BANK_V {
def_cnt_v[dr as u64 as usize] = def_cnt_v[dr as u64 as usize] + 1;
}
if matches!(ins.kind, IrKind::ForInNext) {
def_cnt_v[ins.a as u64 as usize] = def_cnt_v[ins.a as u64 as usize] + 1;
}
}
let nf_tag: u32 = SpecialVar::Nf.bytecode_tag() as u32;
let mut clobbers_nf: bool = false;
let mut pure_num_loop: bool = true;
for i in best_h..(best_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I {
loop_writes_i[dr as u64 as usize] = true;
} else if db == BANK_F {
loop_writes_f[dr as u64 as usize] = true;
}
if !licm_is_pure_num_op(ins.kind) {
pure_num_loop = false;
}
match ins.kind {
IrKind::StFld | IrKind::IncFld | IrKind::Getline | IrKind::StSpec => {
clobbers_nf = true;
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_FLD_CONST || sm.tgt_kind == TGT_FLD_IREG || (sm.tgt_kind == TGT_SPECIAL && sm.tgt_slot == nf_tag) {
clobbers_nf = true;
}
},
IrKind::CallFn => {
let cfi: u64 = FN_USER_BASE as u64 + ins.a as u64;
if (ctx.funcs[cfi as usize].effects.bits & (EFF_CLOBBER_REC_MASK | EFF_WRITES_SPECIAL)) != 0 {
clobbers_nf = true;
}
},
_ => {},
}
}
hoisted.clear();
body.clear();
buf_reserve(&mut body, best_l - best_h);
for i in (best_h + 1)..(best_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
let single_def: bool = (db == BANK_I && def_cnt_i[dr as u64 as usize] == 1) || (db == BANK_F && def_cnt_f[dr as u64 as usize] == 1) || (db == BANK_V && def_cnt_v[dr as u64 as usize] == 1);
let can_hoist: bool = single_def && (match ins.kind {
IrKind::ConstI | IrKind::ConstF | IrKind::ConstS | IrKind::ConstU => true,
IrKind::LdSpec => !clobbers_nf && ins.a == nf_tag,
IrKind::I2F => !pure_num_loop && !loop_writes_i[ins.a as u64 as usize] && first_def_i[ins.a as u64 as usize] < best_h,
IrKind::NegF => !pure_num_loop && !loop_writes_f[ins.a as u64 as usize] && first_def_f[ins.a as u64 as usize] < best_h,
IrKind::AddI | IrKind::SubI | IrKind::MulI => !pure_num_loop && !loop_writes_i[ins.a as u64 as usize] && first_def_i[ins.a as u64 as usize] < best_h && !loop_writes_i[ins.b as u64 as usize] && first_def_i[ins.b as u64 as usize] < best_h,
IrKind::AddF | IrKind::SubF | IrKind::MulF => !pure_num_loop && !loop_writes_f[ins.a as u64 as usize] && first_def_f[ins.a as u64 as usize] < best_h && !loop_writes_f[ins.b as u64 as usize] && first_def_f[ins.b as u64 as usize] < best_h,
_ => false,
});
if can_hoist {
hoisted.push(ins);
if db == BANK_I {
loop_writes_i[dr as u64 as usize] = false;
first_def_i[dr as u64 as usize] = 0;
} else if db == BANK_F {
loop_writes_f[dr as u64 as usize] = false;
first_def_f[dr as u64 as usize] = 0;
}
} else {
body.push(ins);
}
}
if hoisted.is_empty() {
continue;
}
let mut out: Vec<IrInst> = Vec::with_capacity(n as usize);
for i in 0..best_h {
out.push(ctx.funcs[fi as usize].insts[i as usize]);
}
for i in 0..hoisted.len() as u64 {
out.push(hoisted[i as usize]);
}
out.push(ctx.funcs[fi as usize].insts[best_h as usize]);
for i in 0..body.len() as u64 {
out.push(body[i as usize]);
}
for i in (best_l + 1)..n {
out.push(ctx.funcs[fi as usize].insts[i as usize]);
}
ctx.funcs[fi as usize].insts = out;
}
}

pub(crate) fn pass6_licm(ctx: &mut OptCtx) {
for fi in 0..ctx.funcs.len() as u64 {
if ctx.funcs[fi as usize].active {
pass6_licm_func(ctx, fi);
}
}
}
