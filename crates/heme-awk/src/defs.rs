//! `apps/bawk2/defs.blood`.
use crate::*;

pub const MAX_FIELD_INDEX: u32 = 1_048_576;

pub const MAX_STR_BYTES: u64 = 1_073_741_824;

pub const MAX_REGEX_RS_BYTES: u64 = 268_435_456;

pub const MAX_PARSE_DEPTH: u64 = 65_536;

/// Zero-based `u8` declaration-order tags for fieldless enums.
/// Refuses enums with more than 256 variants at compile time, and omits the fallback
/// wildcard arm when `variants.len() == 256` so exhaustiveness stays warning-free.
pub trait BytecodeTag: Sized {
fn bytecode_tag(&self) -> u8;
fn from_u8_tag(tag: u8) -> Option<Self>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSpan {
pub off: u32,
pub len: u32,
}
rt::shown_piece!(ByteSpan);
impl std::fmt::Display for ByteSpan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ByteSpan {{ off: {}, len: {} }}", self.off, self.len)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
Single,
Utf8,
}
rt::shown_piece!(Encoding);
impl std::fmt::Display for Encoding {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Encoding::Single => f.write_str("Encoding.Single"),
Encoding::Utf8 => f.write_str("Encoding.Utf8"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelOp {
Eq,
Ne,
Lt,
Le,
Gt,
Ge,
}
rt::shown_piece!(RelOp);
impl std::fmt::Display for RelOp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RelOp::Eq => f.write_str("RelOp.Eq"),
RelOp::Ne => f.write_str("RelOp.Ne"),
RelOp::Lt => f.write_str("RelOp.Lt"),
RelOp::Le => f.write_str("RelOp.Le"),
RelOp::Gt => f.write_str("RelOp.Gt"),
RelOp::Ge => f.write_str("RelOp.Ge"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
Set,
Add,
Sub,
Mul,
Div,
Mod,
Pow,
}
rt::shown_piece!(AssignOp);
impl std::fmt::Display for AssignOp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
AssignOp::Set => f.write_str("AssignOp.Set"),
AssignOp::Add => f.write_str("AssignOp.Add"),
AssignOp::Sub => f.write_str("AssignOp.Sub"),
AssignOp::Mul => f.write_str("AssignOp.Mul"),
AssignOp::Div => f.write_str("AssignOp.Div"),
AssignOp::Mod => f.write_str("AssignOp.Mod"),
AssignOp::Pow => f.write_str("AssignOp.Pow"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
Add,
Sub,
Mul,
Div,
Mod,
Pow,
Concat,
And,
Or,
Match,
NotMatch,
}
rt::shown_piece!(BinOp);
impl std::fmt::Display for BinOp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BinOp::Add => f.write_str("BinOp.Add"),
BinOp::Sub => f.write_str("BinOp.Sub"),
BinOp::Mul => f.write_str("BinOp.Mul"),
BinOp::Div => f.write_str("BinOp.Div"),
BinOp::Mod => f.write_str("BinOp.Mod"),
BinOp::Pow => f.write_str("BinOp.Pow"),
BinOp::Concat => f.write_str("BinOp.Concat"),
BinOp::And => f.write_str("BinOp.And"),
BinOp::Or => f.write_str("BinOp.Or"),
BinOp::Match => f.write_str("BinOp.Match"),
BinOp::NotMatch => f.write_str("BinOp.NotMatch"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
Plus,
Neg,
Not,
}
rt::shown_piece!(UnOp);
impl std::fmt::Display for UnOp {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
UnOp::Plus => f.write_str("UnOp.Plus"),
UnOp::Neg => f.write_str("UnOp.Neg"),
UnOp::Not => f.write_str("UnOp.Not"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncrKind {
PreInc,
PreDec,
PostInc,
PostDec,
}
rt::shown_piece!(IncrKind);
impl std::fmt::Display for IncrKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
IncrKind::PreInc => f.write_str("IncrKind.PreInc"),
IncrKind::PreDec => f.write_str("IncrKind.PreDec"),
IncrKind::PostInc => f.write_str("IncrKind.PostInc"),
IncrKind::PostDec => f.write_str("IncrKind.PostDec"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedirKind {
None,
Trunc,
Append,
Pipe,
}
rt::shown_piece!(RedirKind);
impl std::fmt::Display for RedirKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RedirKind::None => f.write_str("RedirKind.None"),
RedirKind::Trunc => f.write_str("RedirKind.Trunc"),
RedirKind::Append => f.write_str("RedirKind.Append"),
RedirKind::Pipe => f.write_str("RedirKind.Pipe"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubMode {
Sub,
Gsub,
}
rt::shown_piece!(SubMode);
impl std::fmt::Display for SubMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SubMode::Sub => f.write_str("SubMode.Sub"),
SubMode::Gsub => f.write_str("SubMode.Gsub"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetlineMode {
Plain,
IntoVar,
FromFile,
IntoVarFile,
FromPipe,
IntoVarPipe,
}
rt::shown_piece!(GetlineMode);
impl std::fmt::Display for GetlineMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
GetlineMode::Plain => f.write_str("GetlineMode.Plain"),
GetlineMode::IntoVar => f.write_str("GetlineMode.IntoVar"),
GetlineMode::FromFile => f.write_str("GetlineMode.FromFile"),
GetlineMode::IntoVarFile => f.write_str("GetlineMode.IntoVarFile"),
GetlineMode::FromPipe => f.write_str("GetlineMode.FromPipe"),
GetlineMode::IntoVarPipe => f.write_str("GetlineMode.IntoVarPipe"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialVar {
Nf,
Nr,
Fnr,
Fs,
Rs,
Ofs,
Ors,
Ofmt,
Convfmt,
Subsep,
Rstart,
Rlength,
Filename,
Argc,
}
rt::shown_piece!(SpecialVar);
impl std::fmt::Display for SpecialVar {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SpecialVar::Nf => f.write_str("SpecialVar.Nf"),
SpecialVar::Nr => f.write_str("SpecialVar.Nr"),
SpecialVar::Fnr => f.write_str("SpecialVar.Fnr"),
SpecialVar::Fs => f.write_str("SpecialVar.Fs"),
SpecialVar::Rs => f.write_str("SpecialVar.Rs"),
SpecialVar::Ofs => f.write_str("SpecialVar.Ofs"),
SpecialVar::Ors => f.write_str("SpecialVar.Ors"),
SpecialVar::Ofmt => f.write_str("SpecialVar.Ofmt"),
SpecialVar::Convfmt => f.write_str("SpecialVar.Convfmt"),
SpecialVar::Subsep => f.write_str("SpecialVar.Subsep"),
SpecialVar::Rstart => f.write_str("SpecialVar.Rstart"),
SpecialVar::Rlength => f.write_str("SpecialVar.Rlength"),
SpecialVar::Filename => f.write_str("SpecialVar.Filename"),
SpecialVar::Argc => f.write_str("SpecialVar.Argc"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinFn {
Atan2,
Cos,
Sin,
Exp,
Log,
Sqrt,
Int,
Rand,
Srand,
Index,
Length,
Match,
Split,
Sprintf,
Sub,
Gsub,
Substr,
Tolower,
Toupper,
System,
Close,
Fflush,
}
rt::shown_piece!(BuiltinFn);
impl std::fmt::Display for BuiltinFn {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BuiltinFn::Atan2 => f.write_str("BuiltinFn.Atan2"),
BuiltinFn::Cos => f.write_str("BuiltinFn.Cos"),
BuiltinFn::Sin => f.write_str("BuiltinFn.Sin"),
BuiltinFn::Exp => f.write_str("BuiltinFn.Exp"),
BuiltinFn::Log => f.write_str("BuiltinFn.Log"),
BuiltinFn::Sqrt => f.write_str("BuiltinFn.Sqrt"),
BuiltinFn::Int => f.write_str("BuiltinFn.Int"),
BuiltinFn::Rand => f.write_str("BuiltinFn.Rand"),
BuiltinFn::Srand => f.write_str("BuiltinFn.Srand"),
BuiltinFn::Index => f.write_str("BuiltinFn.Index"),
BuiltinFn::Length => f.write_str("BuiltinFn.Length"),
BuiltinFn::Match => f.write_str("BuiltinFn.Match"),
BuiltinFn::Split => f.write_str("BuiltinFn.Split"),
BuiltinFn::Sprintf => f.write_str("BuiltinFn.Sprintf"),
BuiltinFn::Sub => f.write_str("BuiltinFn.Sub"),
BuiltinFn::Gsub => f.write_str("BuiltinFn.Gsub"),
BuiltinFn::Substr => f.write_str("BuiltinFn.Substr"),
BuiltinFn::Tolower => f.write_str("BuiltinFn.Tolower"),
BuiltinFn::Toupper => f.write_str("BuiltinFn.Toupper"),
BuiltinFn::System => f.write_str("BuiltinFn.System"),
BuiltinFn::Close => f.write_str("BuiltinFn.Close"),
BuiltinFn::Fflush => f.write_str("BuiltinFn.Fflush"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValTag {
Uninit,
Int,
Float,
Str,
Strnum,
RecSpan,
}
rt::shown_piece!(ValTag);
impl std::fmt::Display for ValTag {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ValTag::Uninit => f.write_str("ValTag.Uninit"),
ValTag::Int => f.write_str("ValTag.Int"),
ValTag::Float => f.write_str("ValTag.Float"),
ValTag::Str => f.write_str("ValTag.Str"),
ValTag::Strnum => f.write_str("ValTag.Strnum"),
ValTag::RecSpan => f.write_str("ValTag.RecSpan"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtConv {
Dec,
Uint,
Oct,
HexLo,
HexHi,
FixLo,
FixHi,
ExpLo,
ExpHi,
GenLo,
GenHi,
HexFloatLo,
HexFloatHi,
Str,
Chr,
Pct,
}
rt::shown_piece!(FmtConv);
impl std::fmt::Display for FmtConv {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FmtConv::Dec => f.write_str("FmtConv.Dec"),
FmtConv::Uint => f.write_str("FmtConv.Uint"),
FmtConv::Oct => f.write_str("FmtConv.Oct"),
FmtConv::HexLo => f.write_str("FmtConv.HexLo"),
FmtConv::HexHi => f.write_str("FmtConv.HexHi"),
FmtConv::FixLo => f.write_str("FmtConv.FixLo"),
FmtConv::FixHi => f.write_str("FmtConv.FixHi"),
FmtConv::ExpLo => f.write_str("FmtConv.ExpLo"),
FmtConv::ExpHi => f.write_str("FmtConv.ExpHi"),
FmtConv::GenLo => f.write_str("FmtConv.GenLo"),
FmtConv::GenHi => f.write_str("FmtConv.GenHi"),
FmtConv::HexFloatLo => f.write_str("FmtConv.HexFloatLo"),
FmtConv::HexFloatHi => f.write_str("FmtConv.HexFloatHi"),
FmtConv::Str => f.write_str("FmtConv.Str"),
FmtConv::Chr => f.write_str("FmtConv.Chr"),
FmtConv::Pct => f.write_str("FmtConv.Pct"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtDim {
None,
Lit(u32),
Star,
}
rt::shown_piece!(FmtDim);
impl std::fmt::Display for FmtDim {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FmtDim::None => f.write_str("FmtDim.None"),
FmtDim::Lit(v0) => write!(f, "FmtDim.Lit {{ n: {} }}", v0),
FmtDim::Star => f.write_str("FmtDim.Star"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmtSpec {
pub conv: FmtConv,
/// bit 0 = '-', bit 1 = '+', bit 2 = ' ', bit 3 = '#', bit 4 = '0'
pub flags: u8,
pub width: FmtDim,
pub prec: FmtDim,
}
rt::shown_piece!(FmtSpec);
impl std::fmt::Display for FmtSpec {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FmtSpec {{ conv: {}, flags: {}, width: {}, prec: {} }}", self.conv, self.flags, self.width, self.prec)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmtPart {
Lit { off: u32, len: u32 },
Spec(FmtSpec),
}
rt::shown_piece!(FmtPart);
impl std::fmt::Display for FmtPart {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FmtPart::Lit { off: v0, len: v1 } => write!(f, "FmtPart.Lit {{ off: {}, len: {} }}", v0, v1),
FmtPart::Spec(v0) => write!(f, "FmtPart.Spec {{ spec: {} }}", v0),
}
}
}

#[derive(Debug)]
pub struct FmtPlan {
pub raw: Bytes,
pub parts: Vec<FmtPart>,
pub arg_count: u32,
pub arg_kinds: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegexHandle {
pub id: u32,
pub gen_: u32,
}
rt::shown_piece!(RegexHandle);
impl std::fmt::Display for RegexHandle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RegexHandle {{ id: {}, gen: {} }}", self.id, self.gen_)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmtHandle {
pub id: u32,
pub gen_: u32,
}
rt::shown_piece!(FmtHandle);
impl std::fmt::Display for FmtHandle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FmtHandle {{ id: {}, gen: {} }}", self.id, self.gen_)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsSnap {
DefaultSpace,
SingleByte(u8),
ParagraphByte(u8),
EmptyChars,
Regex(RegexHandle),
ParagraphRegex(RegexHandle),
}
rt::shown_piece!(FsSnap);
impl std::fmt::Display for FsSnap {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FsSnap::DefaultSpace => f.write_str("FsSnap.DefaultSpace"),
FsSnap::SingleByte(v0) => write!(f, "FsSnap.SingleByte {{ sep: {} }}", v0),
FsSnap::ParagraphByte(v0) => write!(f, "FsSnap.ParagraphByte {{ sep: {} }}", v0),
FsSnap::EmptyChars => f.write_str("FsSnap.EmptyChars"),
FsSnap::Regex(v0) => write!(f, "FsSnap.Regex {{ handle: {} }}", v0),
FsSnap::ParagraphRegex(v0) => write!(f, "FsSnap.ParagraphRegex {{ handle: {} }}", v0),
}
}
}

#[derive(Debug)]
pub enum Prefilter {
Any,
Never,
ReqLit { needle: Bytes, exact: bool },
All(Vec<Bytes>),
AnyOf { needles: Vec<Bytes>, exact: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymKind {
Unknown,
Scalar,
Array,
Special,
BuiltinArgv,
BuiltinEnviron,
Func,
}
rt::shown_piece!(SymKind);
impl std::fmt::Display for SymKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SymKind::Unknown => f.write_str("SymKind.Unknown"),
SymKind::Scalar => f.write_str("SymKind.Scalar"),
SymKind::Array => f.write_str("SymKind.Array"),
SymKind::Special => f.write_str("SymKind.Special"),
SymKind::BuiltinArgv => f.write_str("SymKind.BuiltinArgv"),
SymKind::BuiltinEnviron => f.write_str("SymKind.BuiltinEnviron"),
SymKind::Func => f.write_str("SymKind.Func"),
}
}
}

pub const AWK_TY_EMPTY: u8 = 0;

pub const AWK_TY_UNINIT: u8 = 1;

pub const AWK_TY_INT: u8 = 2;

pub const AWK_TY_FLOAT: u8 = 4;

pub const AWK_TY_STR: u8 = 8;

pub const AWK_TY_STRNUM: u8 = 16;

pub const AWK_TY_RECSPAN: u8 = 32;

pub const AWK_TY_ANY: u8 = 63;

/// Static AWK type lattice with a distinct `Uninit` bit (never conflated with numeric `0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AwkType {
pub bits: u8,
}
rt::shown_piece!(AwkType);
impl std::fmt::Display for AwkType {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "AwkType {{ bits: {} }}", self.bits)
}
}

impl AwkType {
#[inline]
pub fn join(self, b: AwkType) -> AwkType {
AwkType { bits: self.bits | b.bits }
}
}

impl AwkType {
#[inline]
pub fn has(self, bit: u8) -> bool {
(self.bits & bit) != 0
}
}

/// Canonical variable storage root (globals, call-stack local slots, `ARGV`, `ENVIRON`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarRoot {
Global(u32),
Local(u32),
BuiltinArgv,
BuiltinEnviron,
}
rt::shown_piece!(VarRoot);
impl std::fmt::Display for VarRoot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
VarRoot::Global(v0) => write!(f, "VarRoot.Global {{ id: {} }}", v0),
VarRoot::Local(v0) => write!(f, "VarRoot.Local {{ abs: {} }}", v0),
VarRoot::BuiltinArgv => f.write_str("VarRoot.BuiltinArgv"),
VarRoot::BuiltinEnviron => f.write_str("VarRoot.BuiltinEnviron"),
}
}
}

/// Runtime state of a function parameter or local variable slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalSlot {
Uninit,
Scalar,
UnresolvedArg(VarRoot),
OwnedArr(u32),
AliasArr(VarRoot),
}
rt::shown_piece!(LocalSlot);
impl std::fmt::Display for LocalSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
LocalSlot::Uninit => f.write_str("LocalSlot.Uninit"),
LocalSlot::Scalar => f.write_str("LocalSlot.Scalar"),
LocalSlot::UnresolvedArg(v0) => write!(f, "LocalSlot.UnresolvedArg {{ root: {} }}", v0),
LocalSlot::OwnedArr(v0) => write!(f, "LocalSlot.OwnedArr {{ id: {} }}", v0),
LocalSlot::AliasArr(v0) => write!(f, "LocalSlot.AliasArr {{ root: {} }}", v0),
}
}
}

pub const EFF_NONE: u32 = 0;

pub const EFF_NEEDS_NF: u32 = 1u32 << 0;

pub const EFF_DYNAMIC_FIELD: u32 = 1u32 << 1;

pub const EFF_READS_REC0: u32 = 1u32 << 2;

pub const EFF_REBUILDS_REC0: u32 = 1u32 << 3;

pub const EFF_WRITES_FIELD: u32 = 1u32 << 4;

pub const EFF_IMPLICIT_REC_TARGET: u32 = 1u32 << 5;

pub const EFF_SPLIT_DEST: u32 = 1u32 << 6;

pub const EFF_READS_FS: u32 = 1u32 << 7;

pub const EFF_CLOBBERS_COUNTERS: u32 = 1u32 << 8;

pub const EFF_MAY_CLOBBER_REC: u32 = 1u32 << 9;

pub const EFF_IO: u32 = 1u32 << 10;

pub const EFF_WRITES_RSTART: u32 = 1u32 << 11;

pub const EFF_VIVIFIES_ARR: u32 = 1u32 << 12;

pub const EFF_GETLINE: u32 = 1u32 << 13;

pub const EFF_EXIT: u32 = 1u32 << 14;

pub const EFF_NEXT: u32 = 1u32 << 15;

pub const EFF_NEXTFILE: u32 = 1u32 << 16;

pub const EFF_WRITES_GLOBAL: u32 = 1u32 << 17;

pub const EFF_WRITES_SPECIAL: u32 = 1u32 << 18;

pub const EFF_SUB_GSUB: u32 = 1u32 << 19;

pub const EFF_MAY_TRAP: u32 = 1u32 << 20;

pub const EFF_SAFE_FORBIDDEN: u32 = 1u32 << 21;

pub const EFF_USES_RAND: u32 = 1u32 << 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectMask {
pub bits: u32,
}
rt::shown_piece!(EffectMask);
impl std::fmt::Display for EffectMask {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "EffectMask {{ bits: {} }}", self.bits)
}
}

impl EffectMask {
#[inline]
pub fn empty() -> EffectMask {
EffectMask { bits: EFF_NONE }
}
}

impl EffectMask {
#[inline]
pub fn has(self, bit: u32) -> bool {
(self.bits & bit) != 0
}
}

#[derive(Debug)]
pub struct ParseError {
pub line: u32,
pub msg: Str,
pub safe: bool,
}

#[derive(Debug)]
pub struct CompileError {
pub line: u32,
pub msg: Str,
pub safe: bool,
}

#[derive(Clone, Debug)]
pub struct RuntimeError {
pub msg: Str,
pub safe: bool,
}

#[derive(Debug)]
pub enum RegexError {
Invalid(Str),
TooDeep,
BudgetExceeded,
}

#[derive(Debug)]
pub struct CliFault {
pub msg: Str,
}

/// Checks whether `name` is one of the 14 POSIX AWK scalar special variables.
pub fn classify_special_var(name: &str) -> Option<SpecialVar> {
if name == "NF" {
return Some(SpecialVar::Nf);
}
if name == "NR" {
return Some(SpecialVar::Nr);
}
if name == "FNR" {
return Some(SpecialVar::Fnr);
}
if name == "FS" {
return Some(SpecialVar::Fs);
}
if name == "RS" {
return Some(SpecialVar::Rs);
}
if name == "OFS" {
return Some(SpecialVar::Ofs);
}
if name == "ORS" {
return Some(SpecialVar::Ors);
}
if name == "OFMT" {
return Some(SpecialVar::Ofmt);
}
if name == "CONVFMT" {
return Some(SpecialVar::Convfmt);
}
if name == "SUBSEP" {
return Some(SpecialVar::Subsep);
}
if name == "RSTART" {
return Some(SpecialVar::Rstart);
}
if name == "RLENGTH" {
return Some(SpecialVar::Rlength);
}
if name == "FILENAME" {
return Some(SpecialVar::Filename);
}
if name == "ARGC" {
return Some(SpecialVar::Argc);
}
None
}

/// Checks whether `name` matches one of the 22 POSIX AWK builtin functions.
pub fn classify_builtin_name(name: &str) -> Option<BuiltinFn> {
if name == "atan2" {
return Some(BuiltinFn::Atan2);
}
if name == "cos" {
return Some(BuiltinFn::Cos);
}
if name == "sin" {
return Some(BuiltinFn::Sin);
}
if name == "exp" {
return Some(BuiltinFn::Exp);
}
if name == "log" {
return Some(BuiltinFn::Log);
}
if name == "sqrt" {
return Some(BuiltinFn::Sqrt);
}
if name == "int" {
return Some(BuiltinFn::Int);
}
if name == "rand" {
return Some(BuiltinFn::Rand);
}
if name == "srand" {
return Some(BuiltinFn::Srand);
}
if name == "index" {
return Some(BuiltinFn::Index);
}
if name == "length" {
return Some(BuiltinFn::Length);
}
if name == "match" {
return Some(BuiltinFn::Match);
}
if name == "split" {
return Some(BuiltinFn::Split);
}
if name == "sprintf" {
return Some(BuiltinFn::Sprintf);
}
if name == "sub" {
return Some(BuiltinFn::Sub);
}
if name == "gsub" {
return Some(BuiltinFn::Gsub);
}
if name == "substr" {
return Some(BuiltinFn::Substr);
}
if name == "tolower" {
return Some(BuiltinFn::Tolower);
}
if name == "toupper" {
return Some(BuiltinFn::Toupper);
}
if name == "system" {
return Some(BuiltinFn::System);
}
if name == "close" {
return Some(BuiltinFn::Close);
}
if name == "fflush" {
return Some(BuiltinFn::Fflush);
}
None
}

/// Whether `b` opens a POSIX bracket inner element (`[:`, `[.`, or `[=`) after `[`.
pub(crate) fn is_posix_bracket_kind(b: u8) -> bool {
b == b':' || b == b'.' || b == b'='
}
