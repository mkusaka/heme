//! `apps/bawk2/syntax.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExprId {
pub raw: u32,
}
rt::shown_piece!(ExprId);
impl std::fmt::Display for ExprId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ExprId {{ raw: {} }}", self.raw)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StmtId {
pub raw: u32,
}
rt::shown_piece!(StmtId);
impl std::fmt::Display for StmtId {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "StmtId {{ raw: {} }}", self.raw)
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprCtx {
Full,
PrintArg,
}
rt::shown_piece!(ExprCtx);
impl std::fmt::Display for ExprCtx {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ExprCtx::Full => f.write_str("ExprCtx.Full"),
ExprCtx::PrintArg => f.write_str("ExprCtx.PrintArg"),
}
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokKind {
Eof,
Newline,
Semi,
Comma,
LParen,
RParen,
LBrace,
RBrace,
LBracket,
RBracket,
Dollar,
Quest,
Colon,
Pipe,
OrOr,
AndAnd,
Tilde,
NotTilde,
Bang,
EqEq,
BangEq,
Lt,
Le,
Gt,
Ge,
GtGt,
Assign,
PlusEq,
MinusEq,
StarEq,
SlashEq,
PercentEq,
CaretEq,
PlusPlus,
MinusMinus,
Plus,
Minus,
Star,
Slash,
Percent,
Caret,
Number,
String,
Ident,
/// `Ident` immediately followed by `(` with zero intervening whitespace.
FuncCallIdent,
KwBegin,
KwEnd,
KwIf,
KwElse,
KwWhile,
KwDo,
KwFor,
KwIn,
KwBreak,
KwContinue,
KwDelete,
KwFunction,
KwReturn,
KwNext,
KwNextfile,
KwExit,
KwPrint,
KwPrintf,
KwGetline,
}
rt::shown_piece!(TokKind);
impl std::fmt::Display for TokKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TokKind::Eof => f.write_str("TokKind.Eof"),
TokKind::Newline => f.write_str("TokKind.Newline"),
TokKind::Semi => f.write_str("TokKind.Semi"),
TokKind::Comma => f.write_str("TokKind.Comma"),
TokKind::LParen => f.write_str("TokKind.LParen"),
TokKind::RParen => f.write_str("TokKind.RParen"),
TokKind::LBrace => f.write_str("TokKind.LBrace"),
TokKind::RBrace => f.write_str("TokKind.RBrace"),
TokKind::LBracket => f.write_str("TokKind.LBracket"),
TokKind::RBracket => f.write_str("TokKind.RBracket"),
TokKind::Dollar => f.write_str("TokKind.Dollar"),
TokKind::Quest => f.write_str("TokKind.Quest"),
TokKind::Colon => f.write_str("TokKind.Colon"),
TokKind::Pipe => f.write_str("TokKind.Pipe"),
TokKind::OrOr => f.write_str("TokKind.OrOr"),
TokKind::AndAnd => f.write_str("TokKind.AndAnd"),
TokKind::Tilde => f.write_str("TokKind.Tilde"),
TokKind::NotTilde => f.write_str("TokKind.NotTilde"),
TokKind::Bang => f.write_str("TokKind.Bang"),
TokKind::EqEq => f.write_str("TokKind.EqEq"),
TokKind::BangEq => f.write_str("TokKind.BangEq"),
TokKind::Lt => f.write_str("TokKind.Lt"),
TokKind::Le => f.write_str("TokKind.Le"),
TokKind::Gt => f.write_str("TokKind.Gt"),
TokKind::Ge => f.write_str("TokKind.Ge"),
TokKind::GtGt => f.write_str("TokKind.GtGt"),
TokKind::Assign => f.write_str("TokKind.Assign"),
TokKind::PlusEq => f.write_str("TokKind.PlusEq"),
TokKind::MinusEq => f.write_str("TokKind.MinusEq"),
TokKind::StarEq => f.write_str("TokKind.StarEq"),
TokKind::SlashEq => f.write_str("TokKind.SlashEq"),
TokKind::PercentEq => f.write_str("TokKind.PercentEq"),
TokKind::CaretEq => f.write_str("TokKind.CaretEq"),
TokKind::PlusPlus => f.write_str("TokKind.PlusPlus"),
TokKind::MinusMinus => f.write_str("TokKind.MinusMinus"),
TokKind::Plus => f.write_str("TokKind.Plus"),
TokKind::Minus => f.write_str("TokKind.Minus"),
TokKind::Star => f.write_str("TokKind.Star"),
TokKind::Slash => f.write_str("TokKind.Slash"),
TokKind::Percent => f.write_str("TokKind.Percent"),
TokKind::Caret => f.write_str("TokKind.Caret"),
TokKind::Number => f.write_str("TokKind.Number"),
TokKind::String => f.write_str("TokKind.String"),
TokKind::Ident => f.write_str("TokKind.Ident"),
TokKind::FuncCallIdent => f.write_str("TokKind.FuncCallIdent"),
TokKind::KwBegin => f.write_str("TokKind.KwBegin"),
TokKind::KwEnd => f.write_str("TokKind.KwEnd"),
TokKind::KwIf => f.write_str("TokKind.KwIf"),
TokKind::KwElse => f.write_str("TokKind.KwElse"),
TokKind::KwWhile => f.write_str("TokKind.KwWhile"),
TokKind::KwDo => f.write_str("TokKind.KwDo"),
TokKind::KwFor => f.write_str("TokKind.KwFor"),
TokKind::KwIn => f.write_str("TokKind.KwIn"),
TokKind::KwBreak => f.write_str("TokKind.KwBreak"),
TokKind::KwContinue => f.write_str("TokKind.KwContinue"),
TokKind::KwDelete => f.write_str("TokKind.KwDelete"),
TokKind::KwFunction => f.write_str("TokKind.KwFunction"),
TokKind::KwReturn => f.write_str("TokKind.KwReturn"),
TokKind::KwNext => f.write_str("TokKind.KwNext"),
TokKind::KwNextfile => f.write_str("TokKind.KwNextfile"),
TokKind::KwExit => f.write_str("TokKind.KwExit"),
TokKind::KwPrint => f.write_str("TokKind.KwPrint"),
TokKind::KwPrintf => f.write_str("TokKind.KwPrintf"),
TokKind::KwGetline => f.write_str("TokKind.KwGetline"),
}
}
}

#[derive(Debug)]
pub struct Token {
pub kind: TokKind,
pub start: u64,
pub end: u64,
pub line: u32,
pub num: f64,
pub text: Str,
pub raw: Bytes,
}

#[derive(Debug)]
pub enum ExprNode {
NumLit(f64),
StrLit(Bytes),
RegexLit(Bytes),
Var(Str),
Group(ExprId),
Field(ExprId),
Index { arr_name: Str, keys: Vec<ExprId> },
Unary { op: UnOp, expr: ExprId },
Binary { op: BinOp, lhs: ExprId, rhs: ExprId },
Rel { op: RelOp, lhs: ExprId, rhs: ExprId },
InArray { keys: Vec<ExprId>, arr_name: Str },
Ternary { cond: ExprId, then_e: ExprId, else_e: ExprId },
Assign { op: AssignOp, target: ExprId, rhs: ExprId },
Incr { kind: IncrKind, target: ExprId },
Builtin { func: BuiltinFn, args: Vec<ExprId> },
Call { name: Str, args: Vec<ExprId> },
Getline { target: Option<ExprId>, source: Option<ExprId>, is_pipe: bool },
}

#[derive(Debug)]
pub enum StmtNode {
Empty,
Expr(ExprId),
Block(Vec<StmtId>),
Print { is_printf: bool, args: Vec<ExprId>, redir: RedirKind, target: Option<ExprId> },
If { cond: ExprId, then_s: StmtId, else_s: Option<StmtId> },
While { cond: ExprId, body: StmtId },
DoWhile { body: StmtId, cond: ExprId },
For { init: Option<StmtId>, cond: Option<ExprId>, post: Option<StmtId>, body: StmtId },
ForIn { var_name: Str, arr_name: Str, body: StmtId },
DeleteElem { arr_name: Str, keys: Vec<ExprId> },
DeleteAll(Str),
Break,
Continue,
Next,
Nextfile,
Exit(Option<ExprId>),
Return(Option<ExprId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulePattern {
Always,
Single(ExprId),
Range { start: ExprId, end: ExprId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleAst {
pub pat: RulePattern,
/// `None` means the default `{ print $0 }` action.
pub action: Option<StmtId>,
pub line: u32,
}

#[derive(Debug)]
pub struct ParamMeta {
pub name: Str,
pub kind: SymKind,
pub is_unused: bool,
}

#[derive(Debug)]
pub struct FnAst {
pub name: Str,
pub params: Vec<ParamMeta>,
pub body: StmtId,
pub line: u32,
}

#[derive(Debug)]
pub struct ProgramAst {
pub exprs: Vec<ExprNode>,
pub expr_lines: Vec<u32>,
pub expr_prec: Vec<u8>,
pub stmts: Vec<StmtNode>,
pub stmt_lines: Vec<u32>,
pub begins: Vec<StmtId>,
pub rules: Vec<RuleAst>,
pub ends: Vec<StmtId>,
pub funcs: Vec<FnAst>,
pub posix_mode: bool,
pub enc: Encoding,
}

impl ProgramAst {
pub fn new(posix_mode: bool, enc: Encoding) -> ProgramAst {
ProgramAst { exprs: Vec::new(), expr_lines: Vec::new(), expr_prec: Vec::new(), stmts: Vec::new(), stmt_lines: Vec::new(), begins: Vec::new(), rules: Vec::new(), ends: Vec::new(), funcs: Vec::new(), posix_mode, enc }
}
}

impl ProgramAst {
pub fn push_expr(&mut self, node: ExprNode, line: u32, prec: u8) -> ExprId {
let id: u32 = self.exprs.len() as u64 as u32;
self.exprs.push(node);
self.expr_lines.push(line);
self.expr_prec.push(prec);
ExprId { raw: id }
}
}

impl ProgramAst {
pub fn push_stmt(&mut self, node: StmtNode, line: u32) -> StmtId {
let id: u32 = self.stmts.len() as u64 as u32;
self.stmts.push(node);
self.stmt_lines.push(line);
StmtId { raw: id }
}
}

#[derive(Debug)]
pub struct Lexer {
pub src: Bytes,
pub pos: u64,
pub line: u32,
pub posix_mode: bool,
pub enc: Encoding,
}

impl Lexer {
pub fn new(src: Bytes, posix_mode: bool, enc: Encoding) -> Lexer {
Lexer { src, pos: 0, line: 1, posix_mode, enc }
}
}

#[inline]
pub fn is_ident_start(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || b == b'_'
}

#[inline]
pub fn is_ident_cont(b: u8) -> bool {
is_ident_start(b) || (b >= b'0' && b <= b'9')
}

pub fn is_valid_awk_varname(raw: &[u8]) -> bool {
if raw.is_empty() || !is_ident_start(raw[0]) {
return false;
}
for i in 1..raw.len() as u64 {
if !is_ident_cont(raw[i as usize]) {
return false;
}
}
true
}

pub(crate) fn classify_keyword(ident: &[u8], posix_mode: bool) -> Option<TokKind> {
let n: u64 = ident.len() as u64;
if n < 2 || n > 8 {
return None;
}
if rt::bytes::eq(ident, b"if") {
return Some(TokKind::KwIf);
}
if rt::bytes::eq(ident, b"in") {
return Some(TokKind::KwIn);
}
if rt::bytes::eq(ident, b"do") {
return Some(TokKind::KwDo);
}
if rt::bytes::eq(ident, b"for") {
return Some(TokKind::KwFor);
}
if rt::bytes::eq(ident, b"END") {
return Some(TokKind::KwEnd);
}
if rt::bytes::eq(ident, b"else") {
return Some(TokKind::KwElse);
}
if rt::bytes::eq(ident, b"next") {
return Some(TokKind::KwNext);
}
if rt::bytes::eq(ident, b"exit") {
return Some(TokKind::KwExit);
}
if !posix_mode && rt::bytes::eq(ident, b"func") {
return Some(TokKind::KwFunction);
}
if rt::bytes::eq(ident, b"BEGIN") {
return Some(TokKind::KwBegin);
}
if rt::bytes::eq(ident, b"while") {
return Some(TokKind::KwWhile);
}
if rt::bytes::eq(ident, b"break") {
return Some(TokKind::KwBreak);
}
if rt::bytes::eq(ident, b"print") {
return Some(TokKind::KwPrint);
}
if rt::bytes::eq(ident, b"delete") {
return Some(TokKind::KwDelete);
}
if rt::bytes::eq(ident, b"return") {
return Some(TokKind::KwReturn);
}
if rt::bytes::eq(ident, b"printf") {
return Some(TokKind::KwPrintf);
}
if rt::bytes::eq(ident, b"getline") {
return Some(TokKind::KwGetline);
}
if rt::bytes::eq(ident, b"continue") {
return Some(TokKind::KwContinue);
}
if rt::bytes::eq(ident, b"function") {
return Some(TokKind::KwFunction);
}
if rt::bytes::eq(ident, b"nextfile") {
return Some(TokKind::KwNextfile);
}
None
}

#[inline]
pub(crate) fn simple_tok(kind: TokKind, start: u64, end: u64, line: u32) -> Token {
Token { kind, start, end, line, num: 0.0, text: Str::new(), raw: Bytes::new() }
}

#[inline]
pub(crate) fn lex_take2(lx: &mut Lexer, start: u64, line: u32, kind: TokKind) -> Token {
lx.pos += 2;
simple_tok(kind, start, start + 2, line)
}

#[inline]
pub(crate) fn lex_pair(lx: &mut Lexer, start: u64, line: u32, next_eq: bool, two: TokKind, one: TokKind) -> Token {
if next_eq {
return lex_take2(lx, start, line, two);
}
lx.pos += 1;
simple_tok(one, start, start + 1, line)
}

impl Lexer {
/// Skips horizontal whitespace, `\\\n`/`\\\r\n` continuations, and `#` comments (preserving `\n`).
pub fn skip_horizontal_ws(&mut self) {
let n: u64 = self.src.len() as u64;
while self.pos < n {
let b: u8 = self.src[self.pos as usize];
if b == b' ' || b == b'\t' || b == b'\r' || b == 12 || b == 11 {
self.pos += 1;
continue;
}
if b == b'\\' {
if self.pos + 1 < n && self.src[(self.pos + 1) as usize] == b'\n' {
self.pos += 2;
self.line += 1;
continue;
}
if self.pos + 2 < n && self.src[(self.pos + 1) as usize] == b'\r' && self.src[(self.pos + 2) as usize] == b'\n' {
self.pos += 3;
self.line += 1;
continue;
}
}
if b == b'#' {
while self.pos < n && self.src[self.pos as usize] != b'\n' {
self.pos += 1;
}
break;
}
break;
}
}
}

impl Lexer {
/// Produces the next AWK token iteratively.
pub fn next_token(&mut self) -> Result<Token, ParseError> {
self.skip_horizontal_ws();
let n: u64 = self.src.len() as u64;
let start: u64 = self.pos;
let line: u32 = self.line;
if start >= n {
return Ok(simple_tok(TokKind::Eof, start, start, line));
}
let b: u8 = self.src[start as usize];
if b == b'\n' {
self.pos += 1;
self.line += 1;
return Ok(simple_tok(TokKind::Newline, start, start + 1, line));
}
if b == b';' {
self.pos += 1;
return Ok(simple_tok(TokKind::Semi, start, start + 1, line));
}
if b == b',' {
self.pos += 1;
return Ok(simple_tok(TokKind::Comma, start, start + 1, line));
}
if b == b'(' {
self.pos += 1;
return Ok(simple_tok(TokKind::LParen, start, start + 1, line));
}
if b == b')' {
self.pos += 1;
return Ok(simple_tok(TokKind::RParen, start, start + 1, line));
}
if b == b'{' {
self.pos += 1;
return Ok(simple_tok(TokKind::LBrace, start, start + 1, line));
}
if b == b'}' {
self.pos += 1;
return Ok(simple_tok(TokKind::RBrace, start, start + 1, line));
}
if b == b'[' {
self.pos += 1;
return Ok(simple_tok(TokKind::LBracket, start, start + 1, line));
}
if b == b']' {
self.pos += 1;
return Ok(simple_tok(TokKind::RBracket, start, start + 1, line));
}
if b == b'$' {
self.pos += 1;
return Ok(simple_tok(TokKind::Dollar, start, start + 1, line));
}
if b == b'?' {
self.pos += 1;
return Ok(simple_tok(TokKind::Quest, start, start + 1, line));
}
if b == b':' {
self.pos += 1;
return Ok(simple_tok(TokKind::Colon, start, start + 1, line));
}
if b == b'~' {
self.pos += 1;
return Ok(simple_tok(TokKind::Tilde, start, start + 1, line));
}
let next: u8 = if start + 1 < n {
self.src[(start + 1) as usize]
} else {
0
};
if b == b'|' {
return Ok(lex_pair(self, start, line, next == b'|', TokKind::OrOr, TokKind::Pipe));
}
if b == b'&' {
if next == b'&' {
return Ok(lex_take2(self, start, line, TokKind::AndAnd));
}
return Err(ParseError { line, msg: Str::lit("syntax error: unexpected '&'"), safe: false });
}
if b == b'!' {
if next == b'=' {
return Ok(lex_take2(self, start, line, TokKind::BangEq));
}
return Ok(lex_pair(self, start, line, next == b'~', TokKind::NotTilde, TokKind::Bang));
}
if b == b'=' {
return Ok(lex_pair(self, start, line, next == b'=', TokKind::EqEq, TokKind::Assign));
}
if b == b'<' {
return Ok(lex_pair(self, start, line, next == b'=', TokKind::Le, TokKind::Lt));
}
if b == b'>' {
if next == b'=' {
return Ok(lex_take2(self, start, line, TokKind::Ge));
}
return Ok(lex_pair(self, start, line, next == b'>', TokKind::GtGt, TokKind::Gt));
}
if b == b'+' {
if next == b'+' {
return Ok(lex_take2(self, start, line, TokKind::PlusPlus));
}
return Ok(lex_pair(self, start, line, next == b'=', TokKind::PlusEq, TokKind::Plus));
}
if b == b'-' {
if next == b'-' {
return Ok(lex_take2(self, start, line, TokKind::MinusMinus));
}
return Ok(lex_pair(self, start, line, next == b'=', TokKind::MinusEq, TokKind::Minus));
}
if b == b'*' {
if !self.posix_mode && next == b'*' {
if start + 2 < n && self.src[(start + 2) as usize] == b'=' {
self.pos += 3;
return Ok(simple_tok(TokKind::CaretEq, start, start + 3, line));
}
return Ok(lex_take2(self, start, line, TokKind::Caret));
}
return Ok(lex_pair(self, start, line, next == b'=', TokKind::StarEq, TokKind::Star));
}
if b == b'/' {
return Ok(lex_pair(self, start, line, next == b'=', TokKind::SlashEq, TokKind::Slash));
}
if b == b'%' {
return Ok(lex_pair(self, start, line, next == b'=', TokKind::PercentEq, TokKind::Percent));
}
if b == b'^' {
return Ok(lex_pair(self, start, line, next == b'=', TokKind::CaretEq, TokKind::Caret));
}
if b == b'"' {
let mut raw_body: Bytes = Bytes::with_capacity(32);
let mut i: u64 = start + 1;
let mut closed: bool = false;
while i < n {
let ch: u8 = self.src[i as usize];
if ch == b'"' {
i += 1;
closed = true;
break;
}
if ch == b'\n' {
return Err(ParseError { line, msg: Str::lit("non-terminated string"), safe: false });
}
if ch == b'\\' {
if i + 1 < n && self.src[(i + 1) as usize] == b'\n' {
i += 2;
self.line += 1;
continue;
}
if i + 2 < n && self.src[(i + 1) as usize] == b'\r' && self.src[(i + 2) as usize] == b'\n' {
i += 3;
self.line += 1;
continue;
}
rt::push_byte(&mut raw_body, b'\\');
if i + 1 < n {
rt::push_byte(&mut raw_body, self.src[(i + 1) as usize]);
i += 2;
} else {
i += 1;
}
continue;
}
rt::push_byte(&mut raw_body, ch);
i += 1;
}
if !closed {
return Err(ParseError { line, msg: Str::lit("non-terminated string"), safe: false });
}
self.pos = i;
let unescaped: Bytes = unescape_awk_bytes(&raw_body, false);
return Ok(Token { kind: TokKind::String, start, end: i, line, num: 0.0, text: Str::new(), raw: unescaped });
}
if (b >= b'0' && b <= b'9') || (b == b'.' && start + 1 < n && self.src[(start + 1) as usize] >= b'0' && self.src[(start + 1) as usize] <= b'9') {
let mut i: u64 = start;
while i < n && self.src[i as usize] >= b'0' && self.src[i as usize] <= b'9' {
i += 1;
}
if i < n && self.src[i as usize] == b'.' {
i += 1;
while i < n && self.src[i as usize] >= b'0' && self.src[i as usize] <= b'9' {
i += 1;
}
}
if i < n && (self.src[i as usize] == b'e' || self.src[i as usize] == b'E') {
let mut j: u64 = i + 1;
if j < n && (self.src[j as usize] == b'+' || self.src[j as usize] == b'-') {
j += 1;
}
if j < n && self.src[j as usize] >= b'0' && self.src[j as usize] <= b'9' {
while j < n && self.src[j as usize] >= b'0' && self.src[j as usize] <= b'9' {
j += 1;
}
i = j;
}
}
let slice = &self.src[start as usize..i as usize];
self.pos = i;
let val: f64 = match rt::num::parse_f64_bytes(slice) { Ok(v) => v, Err(Malformed { .. }) => 0.0, };
return Ok(Token { kind: TokKind::Number, start, end: i, line, num: val, text: Str::new(), raw: Bytes::new() });
}
if is_ident_start(b) {
let mut i: u64 = start + 1;
while i < n && is_ident_cont(self.src[i as usize]) {
i += 1;
}
let slice = &self.src[start as usize..i as usize];
self.pos = i;
if let Some(kw) = classify_keyword(slice, self.posix_mode) {
return Ok(simple_tok(kw, start, i, line));
}
let ident_str: Str = rt::text::from_utf8_lossy(slice);
let is_call: bool = i < n && self.src[i as usize] == b'(';
return Ok(Token { kind: if is_call {
TokKind::FuncCallIdent
} else {
TokKind::Ident
}, start, end: i, line, num: 0.0, text: ident_str, raw: Bytes::new() });
}
Err(ParseError { line, msg: Str::lit("syntax error: unexpected character"), safe: false })
}
}

impl Lexer {
/// Scans a `/regex/` body starting immediately after the opening `/` at `slash_start`.
/// Allows unescaped `/` inside `[...]` bracket expressions (including `[:...:]`, `[....]`, `[=..=]`)
/// in both default and `--posix` modes, matching grammar rule 6 in `INTERFACE.md`.
pub fn scan_regex_from(&mut self, slash_start: u64, line: u32) -> Result<Bytes, ParseError> {
let n: u64 = self.src.len() as u64;
let mut i: u64 = slash_start + 1;
let mut body: Bytes = Bytes::with_capacity(24);
let mut in_class: bool = false;
let mut class_start_idx: u64 = 0;
let mut inner_delim: u8 = 0;
while i < n {
let ch: u8 = self.src[i as usize];
if ch == b'\n' {
return Err(ParseError { line, msg: Str::lit("non-terminated regular expression"), safe: false });
}
if ch == b'\\' {
if i + 1 < n {
let nxt: u8 = self.src[(i + 1) as usize];
if nxt == b'\n' {
return Err(ParseError { line, msg: Str::lit("non-terminated regular expression"), safe: false });
}
if nxt == b'/' {
rt::push_byte(&mut body, b'/');
i += 2;
continue;
}
rt::push_byte(&mut body, b'\\');
if inner_delim != 0 {
// Inside [:, [., or [=, backslash is literal (matching find_bracket_close),
// so leave `nxt` for the closing `:]` / `.]` / `=]` check below.
i += 1;
continue;
}
rt::push_byte(&mut body, nxt);
i += 2;
continue;
}
return Err(ParseError { line, msg: Str::lit("non-terminated regular expression"), safe: false });
}
if !in_class {
if ch == b'/' {
self.pos = i + 1;
return Ok(body);
}
if ch == b'[' {
in_class = true;
class_start_idx = i;
inner_delim = 0;
}
rt::push_byte(&mut body, ch);
i += 1;
continue;
}
if inner_delim != 0 {
if ch == inner_delim && i + 1 < n && self.src[(i + 1) as usize] == b']' {
rt::push_byte(&mut body, ch);
rt::push_byte(&mut body, b']');
inner_delim = 0;
i += 2;
continue;
}
rt::push_byte(&mut body, ch);
i += 1;
continue;
}
if ch == b'[' && i + 1 < n {
let nxt: u8 = self.src[(i + 1) as usize];
if is_posix_bracket_kind(nxt) {
inner_delim = nxt;
rt::push_byte(&mut body, b'[');
rt::push_byte(&mut body, nxt);
i += 2;
continue;
}
}
let is_first_after_open: bool = i == class_start_idx + 1 || (i == class_start_idx + 2 && self.src[(class_start_idx + 1) as usize] == b'^');
if ch == b']' && !is_first_after_open {
in_class = false;
}
rt::push_byte(&mut body, ch);
i += 1;
}
Err(ParseError { line, msg: Str::lit("non-terminated regular expression"), safe: false })
}
}
