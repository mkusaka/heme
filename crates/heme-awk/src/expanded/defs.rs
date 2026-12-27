//! `apps/bawk2/expanded/defs.blood`.
use crate::*;

// Defined in apps/bawk2/defs.blood:69 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum Encoding {
//         Single,
//         Utf8,
//     }
impl BytecodeTag for Encoding {
fn bytecode_tag(&self) -> u8 {
match *self {
Encoding::Single => 0,
Encoding::Utf8 => 1,
}
}
fn from_u8_tag(v0: u8) -> Option<Encoding> {
match v0 {
0 => Some(Encoding::Single),
1 => Some(Encoding::Utf8),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:75 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum RelOp {
//         Eq,
//         Ne,
//         Lt,
//         Le,
//         Gt,
//         Ge,
//     }
impl BytecodeTag for RelOp {
fn bytecode_tag(&self) -> u8 {
match *self {
RelOp::Eq => 0,
RelOp::Ne => 1,
RelOp::Lt => 2,
RelOp::Le => 3,
RelOp::Gt => 4,
RelOp::Ge => 5,
}
}
fn from_u8_tag(v0: u8) -> Option<RelOp> {
match v0 {
0 => Some(RelOp::Eq),
1 => Some(RelOp::Ne),
2 => Some(RelOp::Lt),
3 => Some(RelOp::Le),
4 => Some(RelOp::Gt),
5 => Some(RelOp::Ge),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:85 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum AssignOp {
//         Set,
//         Add,
//         Sub,
//         Mul,
//         Div,
//         Mod,
//         Pow,
//     }
impl BytecodeTag for AssignOp {
fn bytecode_tag(&self) -> u8 {
match *self {
AssignOp::Set => 0,
AssignOp::Add => 1,
AssignOp::Sub => 2,
AssignOp::Mul => 3,
AssignOp::Div => 4,
AssignOp::Mod => 5,
AssignOp::Pow => 6,
}
}
fn from_u8_tag(v0: u8) -> Option<AssignOp> {
match v0 {
0 => Some(AssignOp::Set),
1 => Some(AssignOp::Add),
2 => Some(AssignOp::Sub),
3 => Some(AssignOp::Mul),
4 => Some(AssignOp::Div),
5 => Some(AssignOp::Mod),
6 => Some(AssignOp::Pow),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:96 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum BinOp {
//         Add,
//         Sub,
//         Mul,
//         Div,
//         Mod,
//         Pow,
//         Concat,
//         And,
//         Or,
//         Match,
//         NotMatch,
//     }
impl BytecodeTag for BinOp {
fn bytecode_tag(&self) -> u8 {
match *self {
BinOp::Add => 0,
BinOp::Sub => 1,
BinOp::Mul => 2,
BinOp::Div => 3,
BinOp::Mod => 4,
BinOp::Pow => 5,
BinOp::Concat => 6,
BinOp::And => 7,
BinOp::Or => 8,
BinOp::Match => 9,
BinOp::NotMatch => 10,
}
}
fn from_u8_tag(v0: u8) -> Option<BinOp> {
match v0 {
0 => Some(BinOp::Add),
1 => Some(BinOp::Sub),
2 => Some(BinOp::Mul),
3 => Some(BinOp::Div),
4 => Some(BinOp::Mod),
5 => Some(BinOp::Pow),
6 => Some(BinOp::Concat),
7 => Some(BinOp::And),
8 => Some(BinOp::Or),
9 => Some(BinOp::Match),
10 => Some(BinOp::NotMatch),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:111 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum UnOp {
//         Plus,
//         Neg,
//         Not,
//     }
impl BytecodeTag for UnOp {
fn bytecode_tag(&self) -> u8 {
match *self {
UnOp::Plus => 0,
UnOp::Neg => 1,
UnOp::Not => 2,
}
}
fn from_u8_tag(v0: u8) -> Option<UnOp> {
match v0 {
0 => Some(UnOp::Plus),
1 => Some(UnOp::Neg),
2 => Some(UnOp::Not),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:118 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum IncrKind {
//         PreInc,
//         PreDec,
//         PostInc,
//         PostDec,
//     }
impl BytecodeTag for IncrKind {
fn bytecode_tag(&self) -> u8 {
match *self {
IncrKind::PreInc => 0,
IncrKind::PreDec => 1,
IncrKind::PostInc => 2,
IncrKind::PostDec => 3,
}
}
fn from_u8_tag(v0: u8) -> Option<IncrKind> {
match v0 {
0 => Some(IncrKind::PreInc),
1 => Some(IncrKind::PreDec),
2 => Some(IncrKind::PostInc),
3 => Some(IncrKind::PostDec),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:126 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum RedirKind {
//         None,
//         Trunc,
//         Append,
//         Pipe,
//     }
impl BytecodeTag for RedirKind {
fn bytecode_tag(&self) -> u8 {
match *self {
RedirKind::None => 0,
RedirKind::Trunc => 1,
RedirKind::Append => 2,
RedirKind::Pipe => 3,
}
}
fn from_u8_tag(v0: u8) -> Option<RedirKind> {
match v0 {
0 => Some(RedirKind::None),
1 => Some(RedirKind::Trunc),
2 => Some(RedirKind::Append),
3 => Some(RedirKind::Pipe),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:134 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum SubMode {
//         Sub,
//         Gsub,
//     }
impl BytecodeTag for SubMode {
fn bytecode_tag(&self) -> u8 {
match *self {
SubMode::Sub => 0,
SubMode::Gsub => 1,
}
}
fn from_u8_tag(v0: u8) -> Option<SubMode> {
match v0 {
0 => Some(SubMode::Sub),
1 => Some(SubMode::Gsub),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:140 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum GetlineMode {
//         Plain,
//         IntoVar,
//         FromFile,
//         IntoVarFile,
//         FromPipe,
//         IntoVarPipe,
//     }
impl BytecodeTag for GetlineMode {
fn bytecode_tag(&self) -> u8 {
match *self {
GetlineMode::Plain => 0,
GetlineMode::IntoVar => 1,
GetlineMode::FromFile => 2,
GetlineMode::IntoVarFile => 3,
GetlineMode::FromPipe => 4,
GetlineMode::IntoVarPipe => 5,
}
}
fn from_u8_tag(v0: u8) -> Option<GetlineMode> {
match v0 {
0 => Some(GetlineMode::Plain),
1 => Some(GetlineMode::IntoVar),
2 => Some(GetlineMode::FromFile),
3 => Some(GetlineMode::IntoVarFile),
4 => Some(GetlineMode::FromPipe),
5 => Some(GetlineMode::IntoVarPipe),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:150 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum SpecialVar {
//         Nf,
//         Nr,
//         Fnr,
//         Fs,
//         Rs,
//         Ofs,
//         Ors,
//         Ofmt,
//         Convfmt,
//         Subsep,
//         Rstart,
//         Rlength,
//         Filename,
//         Argc,
//     }
impl BytecodeTag for SpecialVar {
fn bytecode_tag(&self) -> u8 {
match *self {
SpecialVar::Nf => 0,
SpecialVar::Nr => 1,
SpecialVar::Fnr => 2,
SpecialVar::Fs => 3,
SpecialVar::Rs => 4,
SpecialVar::Ofs => 5,
SpecialVar::Ors => 6,
SpecialVar::Ofmt => 7,
SpecialVar::Convfmt => 8,
SpecialVar::Subsep => 9,
SpecialVar::Rstart => 10,
SpecialVar::Rlength => 11,
SpecialVar::Filename => 12,
SpecialVar::Argc => 13,
}
}
fn from_u8_tag(v0: u8) -> Option<SpecialVar> {
match v0 {
0 => Some(SpecialVar::Nf),
1 => Some(SpecialVar::Nr),
2 => Some(SpecialVar::Fnr),
3 => Some(SpecialVar::Fs),
4 => Some(SpecialVar::Rs),
5 => Some(SpecialVar::Ofs),
6 => Some(SpecialVar::Ors),
7 => Some(SpecialVar::Ofmt),
8 => Some(SpecialVar::Convfmt),
9 => Some(SpecialVar::Subsep),
10 => Some(SpecialVar::Rstart),
11 => Some(SpecialVar::Rlength),
12 => Some(SpecialVar::Filename),
13 => Some(SpecialVar::Argc),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:168 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum BuiltinFn {
//         Atan2,
//         Cos,
//         Sin,
//         Exp,
//         Log,
//         Sqrt,
//         Int,
//         Rand,
//         Srand,
//         Index,
//         Length,
//         Match,
//         Split,
//         Sprintf,
//         Sub,
//         Gsub,
//         Substr,
//         Tolower,
//         Toupper,
//         System,
//         Close,
//         Fflush,
//     }
impl BytecodeTag for BuiltinFn {
fn bytecode_tag(&self) -> u8 {
match *self {
BuiltinFn::Atan2 => 0,
BuiltinFn::Cos => 1,
BuiltinFn::Sin => 2,
BuiltinFn::Exp => 3,
BuiltinFn::Log => 4,
BuiltinFn::Sqrt => 5,
BuiltinFn::Int => 6,
BuiltinFn::Rand => 7,
BuiltinFn::Srand => 8,
BuiltinFn::Index => 9,
BuiltinFn::Length => 10,
BuiltinFn::Match => 11,
BuiltinFn::Split => 12,
BuiltinFn::Sprintf => 13,
BuiltinFn::Sub => 14,
BuiltinFn::Gsub => 15,
BuiltinFn::Substr => 16,
BuiltinFn::Tolower => 17,
BuiltinFn::Toupper => 18,
BuiltinFn::System => 19,
BuiltinFn::Close => 20,
BuiltinFn::Fflush => 21,
}
}
fn from_u8_tag(v0: u8) -> Option<BuiltinFn> {
match v0 {
0 => Some(BuiltinFn::Atan2),
1 => Some(BuiltinFn::Cos),
2 => Some(BuiltinFn::Sin),
3 => Some(BuiltinFn::Exp),
4 => Some(BuiltinFn::Log),
5 => Some(BuiltinFn::Sqrt),
6 => Some(BuiltinFn::Int),
7 => Some(BuiltinFn::Rand),
8 => Some(BuiltinFn::Srand),
9 => Some(BuiltinFn::Index),
10 => Some(BuiltinFn::Length),
11 => Some(BuiltinFn::Match),
12 => Some(BuiltinFn::Split),
13 => Some(BuiltinFn::Sprintf),
14 => Some(BuiltinFn::Sub),
15 => Some(BuiltinFn::Gsub),
16 => Some(BuiltinFn::Substr),
17 => Some(BuiltinFn::Tolower),
18 => Some(BuiltinFn::Toupper),
19 => Some(BuiltinFn::System),
20 => Some(BuiltinFn::Close),
21 => Some(BuiltinFn::Fflush),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:194 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum ValTag {
//         Uninit,
//         Int,
//         Float,
//         Str,
//         Strnum,
//         RecSpan,
//     }
impl BytecodeTag for ValTag {
fn bytecode_tag(&self) -> u8 {
match *self {
ValTag::Uninit => 0,
ValTag::Int => 1,
ValTag::Float => 2,
ValTag::Str => 3,
ValTag::Strnum => 4,
ValTag::RecSpan => 5,
}
}
fn from_u8_tag(v0: u8) -> Option<ValTag> {
match v0 {
0 => Some(ValTag::Uninit),
1 => Some(ValTag::Int),
2 => Some(ValTag::Float),
3 => Some(ValTag::Str),
4 => Some(ValTag::Strnum),
5 => Some(ValTag::RecSpan),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:204 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum FmtConv {
//         Dec,
//         Uint,
//         Oct,
//         HexLo,
//         HexHi,
//         FixLo,
//         FixHi,
//         ExpLo,
//         ExpHi,
//         GenLo,
//         GenHi,
//         HexFloatLo,
//         HexFloatHi,
//         Str,
//         Chr,
//         Pct,
//     }
impl BytecodeTag for FmtConv {
fn bytecode_tag(&self) -> u8 {
match *self {
FmtConv::Dec => 0,
FmtConv::Uint => 1,
FmtConv::Oct => 2,
FmtConv::HexLo => 3,
FmtConv::HexHi => 4,
FmtConv::FixLo => 5,
FmtConv::FixHi => 6,
FmtConv::ExpLo => 7,
FmtConv::ExpHi => 8,
FmtConv::GenLo => 9,
FmtConv::GenHi => 10,
FmtConv::HexFloatLo => 11,
FmtConv::HexFloatHi => 12,
FmtConv::Str => 13,
FmtConv::Chr => 14,
FmtConv::Pct => 15,
}
}
fn from_u8_tag(v0: u8) -> Option<FmtConv> {
match v0 {
0 => Some(FmtConv::Dec),
1 => Some(FmtConv::Uint),
2 => Some(FmtConv::Oct),
3 => Some(FmtConv::HexLo),
4 => Some(FmtConv::HexHi),
5 => Some(FmtConv::FixLo),
6 => Some(FmtConv::FixHi),
7 => Some(FmtConv::ExpLo),
8 => Some(FmtConv::ExpHi),
9 => Some(FmtConv::GenLo),
10 => Some(FmtConv::GenHi),
11 => Some(FmtConv::HexFloatLo),
12 => Some(FmtConv::HexFloatHi),
13 => Some(FmtConv::Str),
14 => Some(FmtConv::Chr),
15 => Some(FmtConv::Pct),
_ => None,
}
}
}

// Defined in apps/bawk2/defs.blood:283 as
//     @derive(Copy, std.Eq, std.Show, BytecodeTag)
//     pub enum SymKind {
//         Unknown,
//         Scalar,
//         Array,
//         Special,
//         BuiltinArgv,
//         BuiltinEnviron,
//         Func,
//     }
impl BytecodeTag for SymKind {
fn bytecode_tag(&self) -> u8 {
match *self {
SymKind::Unknown => 0,
SymKind::Scalar => 1,
SymKind::Array => 2,
SymKind::Special => 3,
SymKind::BuiltinArgv => 4,
SymKind::BuiltinEnviron => 5,
SymKind::Func => 6,
}
}
fn from_u8_tag(v0: u8) -> Option<SymKind> {
match v0 {
0 => Some(SymKind::Unknown),
1 => Some(SymKind::Scalar),
2 => Some(SymKind::Array),
3 => Some(SymKind::Special),
4 => Some(SymKind::BuiltinArgv),
5 => Some(SymKind::BuiltinEnviron),
6 => Some(SymKind::Func),
_ => None,
}
}
}
