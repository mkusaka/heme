//! `apps/bawk2/opt/types_demand.blood`.
use crate::*;

// ─── Pass 5: Whole-Program AwkType + Field Demand ────────────────────────────
pub(crate) fn pass5_types_and_demand(ctx: &mut OptCtx) {
let ng: u64 = ctx.global_names.len() as u64;
let mutates_argv: bool = opt_prog_mutates_argv(ctx);
for g in 0..ng {
if mutates_argv || opt_is_cli_var(ctx, &ctx.global_names[g as usize]) {
ctx.global_ty[g as usize] = AwkType { bits: AWK_TY_ANY };
} else {
ctx.global_ty[g as usize] = AwkType { bits: AWK_TY_UNINIT };
}
}
// Seed every defined `BANK_V` register in active functions from `AWK_TY_EMPTY` so the
// fixed point below is strictly monotonic (no narrowing away `AWK_TY_ANY`); any register
// without a definition fails closed to `AWK_TY_ANY`.
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
let nv: u64 = ctx.funcs[fi as usize].v_ty.len() as u64;
let mut has_def: Vec<bool> = vec![false; nv as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::ForInNext) {
has_def[ins.a as u64 as usize] = true;
}
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V {
has_def[dr as u64 as usize] = true;
}
}
for v in 0..nv {
ctx.funcs[fi as usize].v_ty[v as usize] = AwkType { bits: if has_def[v as usize] {
AWK_TY_EMPTY
} else {
AWK_TY_ANY
} };
}
}
let mut converged: bool = false;
for _ in 0..OPT_TYPE_MAX_ROUNDS {
let mut changed: bool = false;
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let mut def_v: u32 = OPT_U32_SENTINEL;
let mut add_bits: u8 = AWK_TY_EMPTY;
match ins.kind {
IrKind::ConstS | IrKind::ToStr | IrKind::ConcatAppend | IrKind::ConcatTake => {
def_v = ins.dst;
add_bits = AWK_TY_STR;
},
IrKind::ConstU => {
def_v = ins.dst;
add_bits = AWK_TY_UNINIT;
},
IrKind::I2V => {
def_v = ins.dst;
add_bits = AWK_TY_INT;
},
IrKind::F2V => {
def_v = ins.dst;
add_bits = AWK_TY_FLOAT;
},
IrKind::MovV => {
def_v = ins.dst;
add_bits = ctx.funcs[fi as usize].v_ty[ins.a as u64 as usize].bits;
},
IrKind::LdG => {
if (ins.flags & 0x0f) != BANK_F {
def_v = ins.dst;
add_bits = ctx.global_ty[ins.a as u64 as usize].bits;
}
},
IrKind::LdL | IrKind::LdFldV | IrKind::ArrLd => {
def_v = ins.dst;
add_bits = AWK_TY_ANY;
},
IrKind::LdSpec => {
if (ins.flags & 0x10) == 0 {
def_v = ins.dst;
add_bits = AWK_TY_ANY;
}
},
IrKind::CallFn => {
if ins.dst != OPT_U32_SENTINEL {
def_v = ins.dst;
add_bits = AWK_TY_ANY;
}
},
IrKind::CallBuiltin => {
def_v = ins.dst;
add_bits = match BuiltinFn::from_u8_tag(ins.flags) {
Some(BuiltinFn::Sprintf) | Some(BuiltinFn::Substr) | Some(BuiltinFn::Tolower) | Some(BuiltinFn::Toupper) => AWK_TY_STR,
Some(BuiltinFn::Length) | Some(BuiltinFn::Index) | Some(BuiltinFn::Match) | Some(BuiltinFn::Split) | Some(BuiltinFn::Sub) | Some(BuiltinFn::Gsub) | Some(BuiltinFn::System) | Some(BuiltinFn::Close) | Some(BuiltinFn::Fflush) => AWK_TY_INT,
Some(BuiltinFn::Atan2) | Some(BuiltinFn::Cos) | Some(BuiltinFn::Sin) | Some(BuiltinFn::Exp) | Some(BuiltinFn::Log) | Some(BuiltinFn::Sqrt) | Some(BuiltinFn::Int) | Some(BuiltinFn::Rand) | Some(BuiltinFn::Srand) => AWK_TY_FLOAT,
None => AWK_TY_ANY,
};
},
IrKind::ForInNext => {
def_v = ins.a;
add_bits = AWK_TY_STR;
},
IrKind::PinV => {
if ins.flags == 0 {
def_v = ins.dst;
add_bits = AWK_TY_STR;
}
},
IrKind::StG => {
let sb: u8 = if (ins.flags & 0x0f) == BANK_F {
AWK_TY_FLOAT
} else {
ctx.funcs[fi as usize].v_ty[ins.a as u64 as usize].bits
};
let g: u64 = ins.dst as u64;
let jt: AwkType = ctx.global_ty[g as usize].join(AwkType { bits: sb });
if jt.bits != ctx.global_ty[g as usize].bits {
ctx.global_ty[g as usize] = jt;
changed = true;
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_GLOBAL_V {
let g: u64 = sm.tgt_slot as u64;
let jt: AwkType = ctx.global_ty[g as usize].join(AwkType { bits: AWK_TY_STR });
if jt.bits != ctx.global_ty[g as usize].bits {
ctx.global_ty[g as usize] = jt;
changed = true;
}
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_GLOBAL_V {
let g: u64 = gm.tgt_slot as u64;
let jt: AwkType = ctx.global_ty[g as usize].join(AwkType { bits: AWK_TY_STR | AWK_TY_STRNUM });
if jt.bits != ctx.global_ty[g as usize].bits {
ctx.global_ty[g as usize] = jt;
changed = true;
}
}
},
_ => {
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V {
def_v = dr;
add_bits = AWK_TY_ANY;
}
},
}
if def_v != OPT_U32_SENTINEL && add_bits != AWK_TY_EMPTY {
let d: u64 = def_v as u64;
let jt: AwkType = ctx.funcs[fi as usize].v_ty[d as usize].join(AwkType { bits: add_bits });
if jt.bits != ctx.funcs[fi as usize].v_ty[d as usize].bits {
ctx.funcs[fi as usize].v_ty[d as usize] = jt;
changed = true;
}
}
}
}
if !changed {
converged = true;
break;
}
}
if !converged {
for g in 0..ng {
ctx.global_ty[g as usize] = AwkType { bits: AWK_TY_ANY };
}
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
for v in 0..ctx.funcs[fi as usize].v_ty.len() as u64 {
ctx.funcs[fi as usize].v_ty[v as usize] = AwkType { bits: AWK_TY_ANY };
}
}
} else {
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
let mut any_empty: bool = false;
for v in 0..ctx.funcs[fi as usize].v_ty.len() as u64 {
if ctx.funcs[fi as usize].v_ty[v as usize].bits == AWK_TY_EMPTY {
any_empty = true;
break;
}
}
if !any_empty {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::StG) && (ins.flags & 0x0f) != BANK_F && ctx.funcs[fi as usize].v_ty[ins.a as u64 as usize].bits == AWK_TY_EMPTY {
ctx.global_ty[ins.dst as u64 as usize] = AwkType { bits: AWK_TY_ANY };
}
}
for v in 0..ctx.funcs[fi as usize].v_ty.len() as u64 {
if ctx.funcs[fi as usize].v_ty[v as usize].bits == AWK_TY_EMPTY {
ctx.funcs[fi as usize].v_ty[v as usize] = AwkType { bits: AWK_TY_ANY };
}
}
}
for g in 0..ng {
if ctx.global_ty[g as usize].bits == AWK_TY_EMPTY {
ctx.global_ty[g as usize] = AwkType { bits: AWK_TY_ANY };
}
}
}
// Compute direct + transitive effects after inlining & DCE (sole owner; widens fail-closed).
let nf: u64 = ctx.funcs.len() as u64;
for fi in 0..nf {
if ctx.funcs[fi as usize].active {
compute_direct_effects(ctx, fi);
}
}
let mut ch: bool = true;
let mut it: u64 = 0;
while ch && it < 32 {
ch = false;
it += 1;
for fi in 0..nf {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !matches!(ins.kind, IrKind::CallFn) {
continue;
}
let cfi: u64 = FN_USER_BASE as u64 + ins.a as u64;
let ne: u32 = ctx.funcs[fi as usize].effects.bits | ctx.funcs[cfi as usize].effects.bits;
if ne != ctx.funcs[fi as usize].effects.bits {
ctx.funcs[fi as usize].effects = EffectMask { bits: ne };
ch = true;
}
if ctx.funcs[cfi as usize].max_field > ctx.funcs[fi as usize].max_field {
ctx.funcs[fi as usize].max_field = ctx.funcs[cfi as usize].max_field;
ch = true;
}
if (ctx.funcs[fi as usize].writes_specials | ctx.funcs[cfi as usize].writes_specials) != ctx.funcs[fi as usize].writes_specials {
ctx.funcs[fi as usize].writes_specials = ctx.funcs[fi as usize].writes_specials | ctx.funcs[cfi as usize].writes_specials;
ch = true;
}
if ctx.funcs[cfi as usize].reads_nr_fnr && !ctx.funcs[fi as usize].reads_nr_fnr {
ctx.funcs[fi as usize].reads_nr_fnr = true;
ch = true;
}
if ctx.funcs[cfi as usize].reads_rec && !ctx.funcs[fi as usize].reads_rec {
ctx.funcs[fi as usize].reads_rec = true;
ch = true;
}
}
}
}
if ch {
let mut all_eff: u32 = EFF_NONE;
let mut all_max_f: u32 = 0;
let mut all_wspec: u16 = 0;
for fi in 0..nf {
all_eff = all_eff | ctx.funcs[fi as usize].effects.bits;
if ctx.funcs[fi as usize].max_field > all_max_f {
all_max_f = ctx.funcs[fi as usize].max_field;
}
all_wspec = all_wspec | ctx.funcs[fi as usize].writes_specials;
}
for fi in 0..nf {
if ctx.funcs[fi as usize].active {
ctx.funcs[fi as usize].effects = EffectMask { bits: all_eff };
ctx.funcs[fi as usize].max_field = all_max_f;
ctx.funcs[fi as usize].writes_specials = all_wspec;
ctx.funcs[fi as usize].reads_nr_fnr = true;
ctx.funcs[fi as usize].reads_rec = true;
}
}
}
}
