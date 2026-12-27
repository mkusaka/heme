//! `apps/bawk2/parser.blood`.
use crate::*;

// Precedence tags stored in `ProgramAst.expr_prec` (cleared by `Group`).
pub(crate) const PREC_ASSIGN: u8 = 1;

pub(crate) const PREC_TERNARY: u8 = 2;

pub(crate) const PREC_OR: u8 = 3;

pub(crate) const PREC_AND: u8 = 4;

pub(crate) const PREC_IN: u8 = 5;

pub(crate) const PREC_MATCH: u8 = 6;

pub(crate) const PREC_REL: u8 = 7;

pub(crate) const PREC_PIPE_GET: u8 = 8;

pub(crate) const PREC_CAT: u8 = 9;

pub(crate) const PREC_ADD: u8 = 10;

pub(crate) const PREC_MUL: u8 = 11;

pub(crate) const PREC_UNARY: u8 = 12;

pub(crate) const PREC_POW: u8 = 13;

pub(crate) const PREC_INCR: u8 = 14;

pub(crate) const PREC_FIELD: u8 = 15;

pub(crate) const PREC_ATOM: u8 = 16;

// Pratt binding powers (see the grammar rules in `INTERFACE.md`).
pub(crate) const BP_ASSIGN_L: u8 = 2;

pub(crate) const BP_ASSIGN_R: u8 = 1;

pub(crate) const BP_TERN_L: u8 = 4;

pub(crate) const BP_TERN_R: u8 = 3;

pub(crate) const BP_OR_L: u8 = 6;

pub(crate) const BP_OR_R: u8 = 7;

pub(crate) const BP_AND_L: u8 = 8;

pub(crate) const BP_AND_R: u8 = 9;

pub(crate) const BP_IN_L: u8 = 10;

pub(crate) const BP_MATCH_L: u8 = 12;

pub(crate) const BP_MATCH_R: u8 = 13;

pub(crate) const BP_REL_L: u8 = 14;

pub(crate) const BP_REL_R: u8 = 15;

pub(crate) const BP_PIPE_GET_L: u8 = 16;

pub(crate) const BP_CAT_L: u8 = 18;

pub(crate) const BP_CAT_R: u8 = 19;

pub(crate) const BP_ADD_L: u8 = 20;

pub(crate) const BP_ADD_R: u8 = 21;

pub(crate) const BP_MUL_L: u8 = 22;

pub(crate) const BP_MUL_R: u8 = 23;

pub(crate) const BP_UNARY_R: u8 = 24;

pub(crate) const BP_POW_L: u8 = 26;

pub(crate) const BP_POW_R: u8 = 25;

pub(crate) const BP_POST_INC_L: u8 = 29;

// Above `BP_POST_INC_L`: the operand is a bare lvalue, so `++b ++c` is `(++b) (++c)`.
pub(crate) const BP_PRE_INC_R: u8 = 30;

pub(crate) const BP_FIELD_R: u8 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockCtx {
Begin,
Rule,
End,
Func,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StmtPlace {
Normal,
ForHeader,
}

#[derive(Debug)]
pub(crate) enum CallKind {
Builtin(BuiltinFn),
User(Str),
}

#[derive(Debug)]
pub(crate) enum PrattFrame {
Unary { op: UnOp, line: u32, outer_bp: u8, outer_ctx: ExprCtx },
PreIncr { kind: IncrKind, line: u32, outer_bp: u8, outer_ctx: ExprCtx },
Field { line: u32, outer_bp: u8, outer_ctx: ExprCtx },
Binary { op: BinOp, prec: u8, lhs: ExprId, line: u32, rhs_assign: bool, outer_bp: u8, outer_ctx: ExprCtx },
Rel { op: RelOp, lhs: ExprId, line: u32, rhs_assign: bool, outer_bp: u8, outer_ctx: ExprCtx },
Assign { op: AssignOp, target: ExprId, line: u32, outer_bp: u8, outer_ctx: ExprCtx },
TernaryThen { cond: ExprId, line: u32, outer_bp: u8, outer_ctx: ExprCtx },
TernaryElse { cond: ExprId, then_e: ExprId, line: u32, rhs_assign: bool, outer_bp: u8, outer_ctx: ExprCtx },
Paren { line: u32, items: Vec<ExprId>, outer_bp: u8, outer_ctx: ExprCtx },
Index { arr_name: Str, line: u32, keys: Vec<ExprId>, outer_bp: u8, outer_ctx: ExprCtx },
Call { kind: CallKind, line: u32, args: Vec<ExprId>, outer_bp: u8, outer_ctx: ExprCtx },
GetlineField { line: u32, pipe_src: Option<ExprId>, outer_bp: u8, outer_ctx: ExprCtx },
GetlineIndex { arr_name: Str, line: u32, pipe_src: Option<ExprId>, keys: Vec<ExprId>, outer_bp: u8, outer_ctx: ExprCtx },
GetlineSrc { target: Option<ExprId>, line: u32, outer_bp: u8, outer_ctx: ExprCtx },
}

#[derive(Debug)]
pub(crate) enum StmtFrame {
Block { line: u32, stmts: Vec<StmtId> },
IfThen { line: u32, cond: ExprId },
IfElse { line: u32, cond: ExprId, then_s: StmtId },
WhileBody { line: u32, cond: ExprId },
DoBody(u32),
ForBody { line: u32, init: Option<StmtId>, cond: Option<ExprId>, post: Option<StmtId> },
ForInBody { line: u32, var_name: Str, arr_name: Str },
}

#[derive(Debug)]
pub(crate) struct Parser {
pub lx: Lexer,
pub cur: Token,
pub ast: ProgramAst,
pub safe_mode: bool,
pub ctx: BlockCtx,
pub loop_depth: u64,
}

// ============================================================================
// Public Entry Points
// ============================================================================
/// Parses raw AWK source bytes with explicit `-safe` sandbox enforcement at parse time.
/// Rejects `system(...)`, `print`/`printf` `>`/`>>`/`|`, `cmd | getline`, and `getline < file`
/// with `ParseError { safe: true }` on every AST path.
pub fn parse_program_safe(src: Bytes, posix_mode: bool, enc: Encoding, safe_mode: bool) -> Result<ProgramAst, ParseError> {
let mut lx: Lexer = Lexer::new(src, posix_mode, enc);
let first: Token = lx.next_token()?;
let mut p: Parser = Parser { lx, cur: first, ast: ProgramAst::new(posix_mode, enc), safe_mode, ctx: BlockCtx::Rule, loop_depth: 0 };
p.parse_top_level()?;
Ok(p.ast)
}

// ============================================================================
// Stack & Token Helpers
// ============================================================================
pub(crate) fn push_pratt(frames: &mut Vec<PrattFrame>, frame: PrattFrame, line: u32) -> Result<(), ParseError> {
if frames.len() as u64 >= MAX_PARSE_DEPTH {
return Err(ParseError { line, msg: Str::lit("expression nesting exceeds limit"), safe: false });
}
frames.push(frame);
Ok(())
}

pub(crate) fn pop_pratt(frames: &mut Vec<PrattFrame>) -> Option<PrattFrame> {
frames.pop().ok_or(NotFound {}).ok()
}

pub(crate) fn push_stmt_frame(frames: &mut Vec<StmtFrame>, frame: StmtFrame, line: u32) -> Result<(), ParseError> {
if frames.len() as u64 >= MAX_PARSE_DEPTH {
return Err(ParseError { line, msg: Str::lit("statement nesting exceeds limit"), safe: false });
}
frames.push(frame);
Ok(())
}

pub(crate) fn pop_stmt_frame(frames: &mut Vec<StmtFrame>) -> Option<StmtFrame> {
frames.pop().ok_or(NotFound {}).ok()
}

#[inline]
pub(crate) fn is_special_or_builtin_arr(name: &str) -> bool {
matches!(classify_special_var(name), Some(_)) || name == "ARGV" || name == "ENVIRON"
}

#[inline]
pub(crate) fn is_plain_ident(tok: &Token) -> bool {
matches!(tok.kind, TokKind::Ident) && matches!(classify_builtin_name(&tok.text), None)
}

#[inline]
pub(crate) fn is_lvalue_expr(ast: &ProgramAst, id: ExprId) -> bool {
match ast.exprs[id.raw as u64 as usize] {
ExprNode::Var(..) | ExprNode::Field(..) | ExprNode::Index { .. } => true,
_ => false,
}
}

#[inline]
pub(crate) fn is_raw_regex(ast: &ProgramAst, id: ExprId) -> bool {
matches!(ast.exprs[id.raw as u64 as usize], ExprNode::RegexLit(..))
}

#[inline]
pub(crate) fn has_rel_root(ast: &ProgramAst, id: ExprId) -> bool {
matches!(ast.exprs[id.raw as u64 as usize], ExprNode::Rel { .. })
}

#[inline]
pub(crate) fn can_start_concat(k: TokKind) -> bool {
match k {
TokKind::Number | TokKind::String | TokKind::Ident | TokKind::FuncCallIdent | TokKind::Dollar | TokKind::LParen | TokKind::Bang | TokKind::PlusPlus | TokKind::MinusMinus | TokKind::KwGetline => true,
_ => false,
}
}

#[inline]
pub(crate) fn assign_op_of(k: TokKind) -> Option<AssignOp> {
match k {
TokKind::Assign => Some(AssignOp::Set),
TokKind::PlusEq => Some(AssignOp::Add),
TokKind::MinusEq => Some(AssignOp::Sub),
TokKind::StarEq => Some(AssignOp::Mul),
TokKind::SlashEq => Some(AssignOp::Div),
TokKind::PercentEq => Some(AssignOp::Mod),
TokKind::CaretEq => Some(AssignOp::Pow),
_ => None,
}
}

#[inline]
pub(crate) fn rel_op_of(k: TokKind, ctx: ExprCtx, posix_mode: bool) -> Option<RelOp> {
let in_print: bool = matches!(ctx, ExprCtx::PrintArg);
if in_print && posix_mode {
return None;
}
match k {
TokKind::EqEq => Some(RelOp::Eq),
TokKind::BangEq => Some(RelOp::Ne),
TokKind::Lt => Some(RelOp::Lt),
TokKind::Le => Some(RelOp::Le),
TokKind::Ge => Some(RelOp::Ge),
TokKind::Gt => if in_print {
None
} else {
Some(RelOp::Gt)
},
_ => None,
}
}

#[inline]
pub(crate) fn mul_op_of(k: TokKind) -> Option<BinOp> {
match k {
TokKind::Star => Some(BinOp::Mul),
TokKind::Slash => Some(BinOp::Div),
TokKind::Percent => Some(BinOp::Mod),
_ => None,
}
}

#[inline]
pub(crate) fn add_op_of(k: TokKind) -> Option<BinOp> {
match k {
TokKind::Plus => Some(BinOp::Add),
TokKind::Minus => Some(BinOp::Sub),
_ => None,
}
}

#[inline]
pub(crate) fn frame_allows_rhs_assign(frames: &Vec<PrattFrame>) -> bool {
if frames.is_empty() {
return false;
}
match &frames[frames.len() - 1] {
PrattFrame::Binary { rhs_assign, .. } => *rhs_assign,
PrattFrame::Rel { rhs_assign, .. } => *rhs_assign,
PrattFrame::TernaryElse { rhs_assign, .. } => *rhs_assign,
_ => false,
}
}

impl Parser {
pub(crate) fn advance(&mut self) -> Result<Token, ParseError> {
let next: Token = self.lx.next_token()?;
Ok(std::mem::replace(&mut self.cur, next))
}
}

impl Parser {
pub(crate) fn peek_kind(&mut self) -> Result<TokKind, ParseError> {
let saved_pos: u64 = self.lx.pos;
let saved_line: u32 = self.lx.line;
let nxt: Token = self.lx.next_token()?;
self.lx.pos = saved_pos;
self.lx.line = saved_line;
Ok(nxt.kind)
}
}

impl Parser {
pub(crate) fn skip_newlines(&mut self) -> Result<(), ParseError> {
while matches!(self.cur.kind, TokKind::Newline) {
let _ = self.advance()?;
}
Ok(())
}
}

impl Parser {
pub(crate) fn skip_seps(&mut self) -> Result<(), ParseError> {
while matches!(self.cur.kind, TokKind::Newline) || matches!(self.cur.kind, TokKind::Semi) {
let _ = self.advance()?;
}
Ok(())
}
}

impl Parser {
pub(crate) fn expect(&mut self, want: TokKind, what: &str) -> Result<Token, ParseError> {
if self.cur.kind == want {
return self.advance();
}
Err(ParseError { line: self.cur.line, msg: rt::text(&[&"syntax error: expected ", &what]), safe: false })
}
}

impl Parser {
pub(crate) fn expect_array_ident(&mut self, msg: &str) -> Result<Str, ParseError> {
if !is_plain_ident(&self.cur) {
return Err(ParseError { line: self.cur.line, msg: rt::owned(&msg), safe: false });
}
let tok: Token = self.advance()?;
Ok(tok.text)
}
}

impl Parser {
#[inline]
pub(crate) fn is_stmt_end(&self) -> bool {
matches!(self.cur.kind, TokKind::Newline) || matches!(self.cur.kind, TokKind::Semi) || matches!(self.cur.kind, TokKind::RBrace) || matches!(self.cur.kind, TokKind::Eof)
}
}

impl Parser {
#[inline]
pub(crate) fn is_print_arg_end(&self, in_for_header: bool) -> bool {
self.is_stmt_end() || (in_for_header && matches!(self.cur.kind, TokKind::RParen)) || matches!(self.cur.kind, TokKind::Gt) || matches!(self.cur.kind, TokKind::GtGt) || matches!(self.cur.kind, TokKind::Pipe)
}
}

impl Parser {
pub(crate) fn consume_stmt_term(&mut self) -> Result<(), ParseError> {
if matches!(self.cur.kind, TokKind::Newline) || matches!(self.cur.kind, TokKind::Semi) {
let _ = self.advance()?;
self.skip_newlines()?;
return Ok(());
}
if matches!(self.cur.kind, TokKind::RBrace) || matches!(self.cur.kind, TokKind::Eof) {
return Ok(());
}
if matches!(self.cur.kind, TokKind::RParen) {
return Err(ParseError { line: self.cur.line, msg: Str::lit("syntax error: extra ')'"), safe: false });
}
Err(ParseError { line: self.cur.line, msg: Str::lit("syntax error: expected statement terminator"), safe: false })
}
}

impl Parser {
pub(crate) fn promote_regex(&mut self, id: ExprId) -> ExprId {
if !is_raw_regex(&self.ast, id) {
return id;
}
let line: u32 = self.ast.expr_lines[id.raw as u64 as usize];
let zero: ExprId = self.ast.push_expr(ExprNode::NumLit(0.0), line, PREC_ATOM);
let rec: ExprId = self.ast.push_expr(ExprNode::Field(zero), line, PREC_FIELD);
self.ast.push_expr(ExprNode::Binary { op: BinOp::Match, lhs: rec, rhs: id }, line, PREC_MATCH)
}
}

impl Parser {
/// Scans `/ere/` at `p.cur.start` (handles both `Slash` and `SlashEq`) and validates with
/// the active `p.ast.enc` and `p.ast.posix_mode`.
pub(crate) fn parse_slash_regex(&mut self) -> Result<ExprId, ParseError> {
let slash_start: u64 = self.cur.start;
let line: u32 = self.cur.line;
let pat: Bytes = self.lx.scan_regex_from(slash_start, line)?;
match 'try_3: {
let _ = match compile_ere(&pat, self.ast.enc, self.ast.posix_mode, false) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(())
} { Ok(()) => {}, Err(RegexError::Invalid(msg)) => return Err(ParseError { line, msg, safe: false }), Err(RegexError::TooDeep) => return Err(ParseError { line, msg: Str::lit("regular expression nesting too deep"), safe: false }), Err(RegexError::BudgetExceeded) => return Err(ParseError { line, msg: Str::lit("regular expression exceeds budget"), safe: false }), };
self.cur = self.lx.next_token()?;
Ok(self.ast.push_expr(ExprNode::RegexLit(pat), line, PREC_ATOM))
}
}

impl Parser {
// ============================================================================
// Unified Builtin & Call Validation (Single Gate, Zero Bypasses)
// ============================================================================
pub(crate) fn normalize_call_arg(&mut self, kind: &CallKind, idx: u64, id: ExprId) -> Result<ExprId, ParseError> {
match kind {
CallKind::Builtin(func) => {
if matches!(*func, BuiltinFn::Index) && idx == 1 && is_raw_regex(&self.ast, id) {
return Err(ParseError { line: self.ast.expr_lines[id.raw as u64 as usize], msg: Str::lit("index() doesn't permit regular expressions"), safe: false });
}
let keep: bool = (idx == 0 && (matches!(*func, BuiltinFn::Sub) || matches!(*func, BuiltinFn::Gsub))) || (idx == 1 && matches!(*func, BuiltinFn::Match)) || (idx == 2 && matches!(*func, BuiltinFn::Split));
if keep {
Ok(id)
} else {
Ok(self.promote_regex(id))
}
},
CallKind::User(..) => Ok(self.promote_regex(id)),
}
}
}

impl Parser {
pub(crate) fn build_builtin_call(&mut self, func: BuiltinFn, args: Vec<ExprId>, line: u32) -> Result<ExprId, ParseError> {
if matches!(func, BuiltinFn::System) && self.safe_mode {
return Err(ParseError { line, msg: Str::lit("system is unsafe"), safe: true });
}
let n: u64 = args.len() as u64;
match func {
BuiltinFn::Rand => if n != 0 {
return Err(ParseError { line, msg: Str::lit("function rand takes no arguments"), safe: false });
},
BuiltinFn::Length => if n > 1 {
return Err(ParseError { line, msg: Str::lit("function length has too many arguments"), safe: false });
},
BuiltinFn::Srand | BuiltinFn::Fflush => if n > 1 {
return Err(ParseError { line, msg: Str::lit("builtin function takes at most 1 argument"), safe: false });
},
BuiltinFn::Cos | BuiltinFn::Sin | BuiltinFn::Exp | BuiltinFn::Log | BuiltinFn::Sqrt | BuiltinFn::Int | BuiltinFn::Tolower | BuiltinFn::Toupper | BuiltinFn::System | BuiltinFn::Close => {
if n != 1 {
return Err(ParseError { line, msg: Str::lit("builtin function expects 1 argument"), safe: false });
}
},
BuiltinFn::Atan2 | BuiltinFn::Index | BuiltinFn::Match => {
if n != 2 {
return Err(ParseError { line, msg: Str::lit("builtin function expects 2 arguments"), safe: false });
}
},
BuiltinFn::Substr => if n < 2 || n > 3 {
return Err(ParseError { line, msg: Str::lit("substr expects 2 or 3 arguments"), safe: false });
},
BuiltinFn::Split => {
if n < 2 || n > 3 {
return Err(ParseError { line, msg: Str::lit("split expects 2 or 3 arguments"), safe: false });
}
if !matches!(self.ast.exprs[args[1].raw as u64 as usize], ExprNode::Var(..)) {
return Err(ParseError { line, msg: Str::lit("syntax error: second argument of split must be an array name"), safe: false });
}
},
BuiltinFn::Sub | BuiltinFn::Gsub => {
if n < 2 || n > 3 {
return Err(ParseError { line, msg: Str::lit("sub/gsub expects 2 or 3 arguments"), safe: false });
}
if n == 3 && !is_lvalue_expr(&self.ast, args[2]) {
return Err(ParseError { line, msg: Str::lit("syntax error: third argument of sub/gsub must be an lvalue"), safe: false });
}
},
BuiltinFn::Sprintf => if n < 1 {
return Err(ParseError { line, msg: Str::lit("sprintf requires at least 1 argument"), safe: false });
},
}
Ok(self.ast.push_expr(ExprNode::Builtin { func, args }, line, PREC_ATOM))
}
}

impl Parser {
pub(crate) fn finish_call(&mut self, kind: CallKind, args: Vec<ExprId>, line: u32) -> Result<ExprId, ParseError> {
match kind {
CallKind::Builtin(func) => self.build_builtin_call(func, args, line),
CallKind::User(name) => Ok(self.ast.push_expr(ExprNode::Call { name, args }, line, PREC_ATOM)),
}
}
}

impl Parser {
// ============================================================================
// Top-Level Rules & Function Definitions
// ============================================================================
pub(crate) fn parse_rule_action(&mut self, err_msg: &str) -> Result<Option<StmtId>, ParseError> {
if matches!(self.cur.kind, TokKind::LBrace) {
return Ok(Some(self.parse_stmt_root(true)?));
}
if matches!(self.cur.kind, TokKind::Newline) || matches!(self.cur.kind, TokKind::Semi) || matches!(self.cur.kind, TokKind::Eof) {
return Ok(None);
}
Err(ParseError { line: self.cur.line, msg: rt::owned(&err_msg), safe: false })
}
}

impl Parser {
pub(crate) fn parse_top_level(&mut self) -> Result<(), ParseError> {
self.skip_seps()?;
while !matches!(self.cur.kind, TokKind::Eof) {
let line: u32 = self.cur.line;
if matches!(self.cur.kind, TokKind::KwBegin) {
let _ = self.advance()?;
self.skip_newlines()?;
if !matches!(self.cur.kind, TokKind::LBrace) {
return Err(ParseError { line: self.cur.line, msg: Str::lit("expected '{' after BEGIN"), safe: false });
}
self.ctx = BlockCtx::Begin;
let body: StmtId = self.parse_stmt_root(true)?;
self.ctx = BlockCtx::Rule;
self.ast.begins.push(body);
} else if matches!(self.cur.kind, TokKind::KwEnd) {
let _ = self.advance()?;
self.skip_newlines()?;
if !matches!(self.cur.kind, TokKind::LBrace) {
return Err(ParseError { line: self.cur.line, msg: Str::lit("expected '{' after END"), safe: false });
}
self.ctx = BlockCtx::End;
let body: StmtId = self.parse_stmt_root(true)?;
self.ctx = BlockCtx::Rule;
self.ast.ends.push(body);
} else if matches!(self.cur.kind, TokKind::KwFunction) {
self.parse_func_def()?;
} else if matches!(self.cur.kind, TokKind::LBrace) {
self.ctx = BlockCtx::Rule;
let body: StmtId = self.parse_stmt_root(true)?;
self.ast.rules.push(RuleAst { pat: RulePattern::Always, action: Some(body), line });
} else {
self.ctx = BlockCtx::Rule;
let pat1: ExprId = self.parse_expr(0, ExprCtx::Full)?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
let pat2: ExprId = self.parse_expr(0, ExprCtx::Full)?;
let action: Option<StmtId> = self.parse_rule_action("syntax error in range rule")?;
self.ast.rules.push(RuleAst { pat: RulePattern::Range { start: pat1, end: pat2 }, action, line });
} else {
let action: Option<StmtId> = self.parse_rule_action("syntax error after pattern")?;
self.ast.rules.push(RuleAst { pat: RulePattern::Single(pat1), action, line });
}
}
self.skip_seps()?;
}
Ok(())
}
}

impl Parser {
pub(crate) fn parse_func_def(&mut self) -> Result<(), ParseError> {
let kw_tok: Token = self.advance()?;
let kw_line: u32 = kw_tok.line;
let fname: Str = if matches!(self.cur.kind, TokKind::Ident) || matches!(self.cur.kind, TokKind::FuncCallIdent) {
let t: Token = self.advance()?;
t.text
} else {
return Err(ParseError { line: kw_line, msg: Str::lit("syntax error: expected function name"), safe: false });
};
if matches!(classify_builtin_name(&fname), Some(_)) {
return Err(ParseError { line: kw_line, msg: rt::text(&[&"syntax error: can't redefine builtin '", &fname, &"'"]), safe: false });
}
if is_special_or_builtin_arr(&fname) {
return Err(ParseError { line: kw_line, msg: rt::text(&[&"syntax error: function name '", &fname, &"' collides with special variable"]), safe: false });
}
for fi in 0..self.ast.funcs.len() as u64 {
if self.ast.funcs[fi as usize].name == fname {
return Err(ParseError { line: kw_line, msg: rt::text(&[&"can't define function '", &fname, &"' more than once"]), safe: false });
}
}
let _ = self.expect(TokKind::LParen, "'('")?;
self.skip_newlines()?;
let mut params: Vec<ParamMeta> = Vec::new();
if !matches!(self.cur.kind, TokKind::RParen) {
loop {
if !matches!(self.cur.kind, TokKind::Ident) {
return Err(ParseError { line: self.cur.line, msg: rt::text(&[&"syntax error in parameter list of '", &fname, &"'"]), safe: false });
}
let ptok: Token = self.advance()?;
let pline: u32 = ptok.line;
let pname = &ptok.text;
if *pname == fname {
return Err(ParseError { line: pline, msg: rt::text(&[&"'", &fname, &"' is both function name and parameter name"]), safe: false });
}
if is_special_or_builtin_arr(pname) {
return Err(ParseError { line: pline, msg: rt::text(&[&"function '", &fname, &"': cannot use special variable '", &pname, &"' as parameter"]), safe: false });
}
if matches!(classify_builtin_name(pname), Some(_)) {
return Err(ParseError { line: pline, msg: rt::text(&[&"function '", &fname, &"': cannot use builtin '", &pname, &"' as parameter"]), safe: false });
}
for pi in 0..params.len() as u64 {
if params[pi as usize].name == *pname {
return Err(ParseError { line: pline, msg: rt::text(&[&"function '", &fname, &"': duplicate argument '", &pname, &"'"]), safe: false });
}
}
if params.len() as u64 >= MAX_PARSE_DEPTH {
return Err(ParseError { line: pline, msg: rt::text(&[&"function '", &fname, &"': parameter count exceeds limit"]), safe: false });
}
params.push(ParamMeta { name: rt::owned(&pname), kind: SymKind::Unknown, is_unused: false });
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
} else {
break;
}
}
}
let _ = self.expect(TokKind::RParen, "')'")?;
self.skip_newlines()?;
if !matches!(self.cur.kind, TokKind::LBrace) {
return Err(ParseError { line: self.cur.line, msg: rt::text(&[&"expected '{' for function body of '", &fname, &"'"]), safe: false });
}
let prev_ctx: BlockCtx = self.ctx;
self.ctx = BlockCtx::Func;
let body: StmtId = self.parse_stmt_root(true)?;
self.ctx = prev_ctx;
self.ast.funcs.push(FnAst { name: fname, params, body, line: kw_line });
Ok(())
}
}

impl Parser {
// ============================================================================
// Iterative Statement Parser (`Vec<StmtFrame>`)
// ============================================================================
pub(crate) fn parse_paren_cond(&mut self) -> Result<ExprId, ParseError> {
let _ = self.expect(TokKind::LParen, "'('")?;
self.skip_newlines()?;
let cond: ExprId = self.parse_expr(0, ExprCtx::Full)?;
self.skip_newlines()?;
let _ = self.expect(TokKind::RParen, "')'")?;
Ok(cond)
}
}

impl Parser {
pub(crate) fn require_record_ctx(&self, line: u32) -> Result<(), ParseError> {
match self.ctx {
BlockCtx::Begin => Err(ParseError { line, msg: Str::lit("illegal next or nextfile from BEGIN"), safe: false }),
BlockCtx::End => Err(ParseError { line, msg: Str::lit("illegal next or nextfile from END"), safe: false }),
BlockCtx::Rule | BlockCtx::Func => Ok(()),
}
}
}

impl Parser {
pub(crate) fn parse_stmt_root(&mut self, require_brace: bool) -> Result<StmtId, ParseError> {
let mut frames: Vec<StmtFrame> = Vec::new();
let mut want_stmt: bool = true;
let mut cur_stmt: StmtId = StmtId { raw: 0 };
loop {
if want_stmt {
self.skip_newlines()?;
let line: u32 = self.cur.line;
if require_brace && frames.is_empty() && !matches!(self.cur.kind, TokKind::LBrace) {
return Err(ParseError { line, msg: Str::lit("syntax error: expected '{'"), safe: false });
}
match self.cur.kind {
TokKind::LBrace => {
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RBrace) {
let _ = self.advance()?;
cur_stmt = self.ast.push_stmt(StmtNode::Block(Vec::new()), line);
want_stmt = false;
} else {
push_stmt_frame(&mut frames, StmtFrame::Block { line, stmts: Vec::new() }, line)?;
want_stmt = true;
}
},
TokKind::Semi => {
let _ = self.advance()?;
cur_stmt = self.ast.push_stmt(StmtNode::Empty, line);
want_stmt = false;
},
TokKind::KwIf => {
let _ = self.advance()?;
let cond: ExprId = self.parse_paren_cond()?;
push_stmt_frame(&mut frames, StmtFrame::IfThen { line, cond }, line)?;
want_stmt = true;
},
TokKind::KwWhile => {
let _ = self.advance()?;
let cond: ExprId = self.parse_paren_cond()?;
self.loop_depth += 1;
push_stmt_frame(&mut frames, StmtFrame::WhileBody { line, cond }, line)?;
want_stmt = true;
},
TokKind::KwDo => {
let _ = self.advance()?;
self.loop_depth += 1;
push_stmt_frame(&mut frames, StmtFrame::DoBody(line), line)?;
want_stmt = true;
},
TokKind::KwFor => {
let frame: StmtFrame = self.parse_for_header(line)?;
self.loop_depth += 1;
push_stmt_frame(&mut frames, frame, line)?;
want_stmt = true;
},
TokKind::KwBreak => {
let _ = self.advance()?;
if self.loop_depth == 0 {
return Err(ParseError { line, msg: Str::lit("break illegal outside of loops"), safe: false });
}
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Break, line);
want_stmt = false;
},
TokKind::KwContinue => {
let _ = self.advance()?;
if self.loop_depth == 0 {
return Err(ParseError { line, msg: Str::lit("continue illegal outside of loops"), safe: false });
}
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Continue, line);
want_stmt = false;
},
TokKind::KwNext => {
let _ = self.advance()?;
self.require_record_ctx(line)?;
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Next, line);
want_stmt = false;
},
TokKind::KwNextfile => {
let _ = self.advance()?;
self.require_record_ctx(line)?;
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Nextfile, line);
want_stmt = false;
},
TokKind::KwExit => {
let _ = self.advance()?;
let code: Option<ExprId> = if self.is_stmt_end() {
None
} else {
Some(self.parse_expr(0, ExprCtx::Full)?)
};
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Exit(code), line);
want_stmt = false;
},
TokKind::KwReturn => {
let _ = self.advance()?;
if !matches!(self.ctx, BlockCtx::Func) {
return Err(ParseError { line, msg: Str::lit("return not in function"), safe: false });
}
let val: Option<ExprId> = if self.is_stmt_end() {
None
} else {
Some(self.parse_expr(0, ExprCtx::Full)?)
};
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::Return(val), line);
want_stmt = false;
},
TokKind::KwFunction => return Err(ParseError { line, msg: Str::lit("illegal nested function"), safe: false }),
TokKind::KwBegin | TokKind::KwEnd => return Err(ParseError { line, msg: Str::lit("syntax error: illegal BEGIN/END inside block"), safe: false }),
TokKind::RBrace => return Err(ParseError { line, msg: Str::lit("syntax error: unexpected '}'"), safe: false }),
TokKind::Eof => return Err(ParseError { line, msg: Str::lit("syntax error: unexpected end of input"), safe: false }),
_ => {
cur_stmt = self.parse_simple_stmt(StmtPlace::Normal)?;
self.consume_stmt_term()?;
want_stmt = false;
},
}
continue;
}
let Some(frame) = pop_stmt_frame(&mut frames) else {
return Ok(cur_stmt);
};
match frame {
StmtFrame::Block { line, mut stmts } => {
stmts.push(cur_stmt);
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RBrace) {
let _ = self.advance()?;
cur_stmt = self.ast.push_stmt(StmtNode::Block(stmts), line);
} else if matches!(self.cur.kind, TokKind::Eof) {
return Err(ParseError { line, msg: Str::lit("syntax error: unterminated '{'"), safe: false });
} else {
frames.push(StmtFrame::Block { line, stmts });
want_stmt = true;
}
},
StmtFrame::IfThen { line, cond } => {
self.skip_seps()?;
if matches!(self.cur.kind, TokKind::KwElse) {
let _ = self.advance()?;
frames.push(StmtFrame::IfElse { line, cond, then_s: cur_stmt });
want_stmt = true;
} else {
cur_stmt = self.ast.push_stmt(StmtNode::If { cond, then_s: cur_stmt, else_s: None }, line);
}
},
StmtFrame::IfElse { line, cond, then_s } => {
cur_stmt = self.ast.push_stmt(StmtNode::If { cond, then_s, else_s: Some(cur_stmt) }, line);
},
StmtFrame::WhileBody { line, cond } => {
self.loop_depth -= 1;
cur_stmt = self.ast.push_stmt(StmtNode::While { cond, body: cur_stmt }, line);
},
StmtFrame::DoBody(line) => {
self.loop_depth -= 1;
self.skip_seps()?;
let _ = self.expect(TokKind::KwWhile, "'while'")?;
let cond: ExprId = self.parse_paren_cond()?;
self.consume_stmt_term()?;
cur_stmt = self.ast.push_stmt(StmtNode::DoWhile { body: cur_stmt, cond }, line);
},
StmtFrame::ForBody { line, init, cond, post } => {
self.loop_depth -= 1;
cur_stmt = self.ast.push_stmt(StmtNode::For { init, cond, post, body: cur_stmt }, line);
},
StmtFrame::ForInBody { line, var_name, arr_name } => {
self.loop_depth -= 1;
cur_stmt = self.ast.push_stmt(StmtNode::ForIn { var_name, arr_name, body: cur_stmt }, line);
},
}
}
}
}

impl Parser {
pub(crate) fn parse_for_header(&mut self, line: u32) -> Result<StmtFrame, ParseError> {
let _ = self.advance()?; // `for`
let _ = self.expect(TokKind::LParen, "'('")?;
self.skip_newlines()?;
if is_plain_ident(&self.cur) {
let saved_pos: u64 = self.lx.pos;
let saved_line: u32 = self.lx.line;
let n1: Token = self.lx.next_token()?;
if matches!(n1.kind, TokKind::KwIn) {
let n2: Token = self.lx.next_token()?;
let mut n3: Token = self.lx.next_token()?;
while matches!(n3.kind, TokKind::Newline) {
n3 = self.lx.next_token()?;
}
if is_plain_ident(&n2) && matches!(n3.kind, TokKind::RParen) {
let var_name: Str = self.cur.text.clone();
let arr_name = &n2.text;
self.cur = self.lx.next_token()?;
return Ok(StmtFrame::ForInBody { line, var_name, arr_name: rt::owned(&arr_name) });
}
}
self.lx.pos = saved_pos;
self.lx.line = saved_line;
}
let init: Option<StmtId> = if matches!(self.cur.kind, TokKind::Semi) {
None
} else {
Some(self.parse_simple_stmt(StmtPlace::ForHeader)?)
};
let _ = self.expect(TokKind::Semi, "';'")?;
self.skip_newlines()?;
let cond: Option<ExprId> = if matches!(self.cur.kind, TokKind::Semi) {
None
} else {
Some(self.parse_expr(0, ExprCtx::Full)?)
};
let _ = self.expect(TokKind::Semi, "';'")?;
self.skip_newlines()?;
let post: Option<StmtId> = if matches!(self.cur.kind, TokKind::RParen) {
None
} else {
Some(self.parse_simple_stmt(StmtPlace::ForHeader)?)
};
self.skip_newlines()?;
let _ = self.expect(TokKind::RParen, "')'")?;
Ok(StmtFrame::ForBody { line, init, cond, post })
}
}

impl Parser {
pub(crate) fn parse_simple_stmt(&mut self, place: StmtPlace) -> Result<StmtId, ParseError> {
let line: u32 = self.cur.line;
if matches!(self.cur.kind, TokKind::KwDelete) {
let _ = self.advance()?;
let arr_name: Str = self.expect_array_ident("syntax error: expected array name after delete")?;
if matches!(self.cur.kind, TokKind::LBracket) {
let bline: u32 = self.cur.line;
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RBracket) {
return Err(ParseError { line: bline, msg: Str::lit("syntax error: empty subscript in delete"), safe: false });
}
let mut keys: Vec<ExprId> = Vec::new();
loop {
keys.push(self.parse_expr(0, ExprCtx::Full)?);
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
} else {
break;
}
}
let _ = self.expect(TokKind::RBracket, "']'")?;
return Ok(self.ast.push_stmt(StmtNode::DeleteElem { arr_name, keys }, line));
}
return Ok(self.ast.push_stmt(StmtNode::DeleteAll(arr_name), line));
}
if matches!(self.cur.kind, TokKind::KwPrint) || matches!(self.cur.kind, TokKind::KwPrintf) {
let is_printf: bool = matches!(self.cur.kind, TokKind::KwPrintf);
let _ = self.advance()?;
return self.parse_print_stmt(is_printf, line, place);
}
// Standalone expressions (including string literals) are valid `StmtNode.Expr`.
let expr: ExprId = self.parse_expr(0, ExprCtx::Full)?;
Ok(self.ast.push_stmt(StmtNode::Expr(expr), line))
}
}

impl Parser {
pub(crate) fn parse_print_tail(&mut self, args: &mut Vec<ExprId>, has_rel: &mut bool) -> Result<(), ParseError> {
while matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
let arg: ExprId = self.parse_expr(0, ExprCtx::PrintArg)?;
if has_rel_root(&self.ast, arg) {
*has_rel = true;
}
args.push(arg);
}
Ok(())
}
}

impl Parser {
/// Parses `print` / `printf` argument lists and optional output redirection (`>`, `>>`, `|`).
pub(crate) fn parse_print_stmt(&mut self, is_printf: bool, line: u32, place: StmtPlace) -> Result<StmtId, ParseError> {
let in_for_header: bool = matches!(place, StmtPlace::ForHeader);
let mut args: Vec<ExprId> = Vec::new();
let mut unparen_rel: bool = false;
if self.is_print_arg_end(in_for_header) {
if is_printf {
return Err(ParseError { line, msg: Str::lit("syntax error: printf requires a format string"), safe: false });
}
} else if matches!(self.cur.kind, TokKind::LParen) {
let lp_line: u32 = self.cur.line;
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RParen) {
return Err(ParseError { line: lp_line, msg: Str::lit("syntax error: empty argument list"), safe: false });
}
let first_inner: ExprId = self.parse_expr(0, ExprCtx::Full)?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let mut items: Vec<ExprId> = vec![first_inner];
while matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
items.push(self.parse_expr(0, ExprCtx::Full)?);
self.skip_newlines()?;
}
let _ = self.expect(TokKind::RParen, "')'")?;
if matches!(self.cur.kind, TokKind::KwIn) {
let _ = self.advance()?;
let arr_name: Str = self.expect_array_ident("syntax error: expected array name after 'in'")?;
let seed: ExprId = self.ast.push_expr(ExprNode::InArray { keys: items, arr_name }, lp_line, PREC_IN);
let full_first: ExprId = self.parse_expr_from(seed, 0, ExprCtx::PrintArg)?;
if has_rel_root(&self.ast, full_first) {
unparen_rel = true;
}
args.push(full_first);
self.parse_print_tail(&mut args, &mut unparen_rel)?;
} else {
args = items;
}
} else {
let _ = self.expect(TokKind::RParen, "')'")?;
let grouped: ExprId = self.ast.push_expr(ExprNode::Group(first_inner), lp_line, PREC_ATOM);
if self.is_print_arg_end(in_for_header) {
args.push(grouped);
} else if matches!(self.cur.kind, TokKind::Comma) {
args.push(grouped);
self.parse_print_tail(&mut args, &mut unparen_rel)?;
} else {
let full_first: ExprId = self.parse_expr_from(grouped, 0, ExprCtx::PrintArg)?;
if has_rel_root(&self.ast, full_first) {
unparen_rel = true;
}
args.push(full_first);
self.parse_print_tail(&mut args, &mut unparen_rel)?;
}
}
} else {
let first_arg: ExprId = self.parse_expr(0, ExprCtx::PrintArg)?;
if has_rel_root(&self.ast, first_arg) {
unparen_rel = true;
}
args.push(first_arg);
self.parse_print_tail(&mut args, &mut unparen_rel)?;
}
if unparen_rel && (matches!(self.cur.kind, TokKind::Gt) || matches!(self.cur.kind, TokKind::GtGt)) {
return Err(ParseError { line: self.cur.line, msg: Str::lit("comparison before print redirection requires parentheses"), safe: false });
}
let mut redir: RedirKind = RedirKind::None;
let mut target: Option<ExprId> = None;
if matches!(self.cur.kind, TokKind::Gt) {
if self.safe_mode {
return Err(ParseError { line: self.cur.line, msg: Str::lit("print > is unsafe"), safe: true });
}
let _ = self.advance()?;
redir = RedirKind::Trunc;
target = Some(self.parse_expr(0, ExprCtx::Full)?);
} else if matches!(self.cur.kind, TokKind::GtGt) {
if self.safe_mode {
return Err(ParseError { line: self.cur.line, msg: Str::lit("print >> is unsafe"), safe: true });
}
let _ = self.advance()?;
redir = RedirKind::Append;
target = Some(self.parse_expr(0, ExprCtx::Full)?);
} else if matches!(self.cur.kind, TokKind::Pipe) {
if self.safe_mode {
return Err(ParseError { line: self.cur.line, msg: Str::lit("print | is unsafe"), safe: true });
}
let _ = self.advance()?;
redir = RedirKind::Pipe;
target = Some(self.parse_expr(0, ExprCtx::Full)?);
}
Ok(self.ast.push_stmt(StmtNode::Print { is_printf, args, redir, target }, line))
}
}

impl Parser {
// ============================================================================
// Iterative Pratt Expression Parser (`Vec<PrattFrame>`)
// ============================================================================
pub(crate) fn parse_expr(&mut self, min_bp: u8, ctx: ExprCtx) -> Result<ExprId, ParseError> {
self.parse_expr_engine(None, min_bp, ctx)
}
}

impl Parser {
pub(crate) fn parse_expr_from(&mut self, seed: ExprId, min_bp: u8, ctx: ExprCtx) -> Result<ExprId, ParseError> {
self.parse_expr_engine(Some(seed), min_bp, ctx)
}
}

impl Parser {
pub(crate) fn finish_getline_target(&mut self, frames: &mut Vec<PrattFrame>, line: u32, target: Option<ExprId>, pipe_src: Option<ExprId>, min_bp: u8, ctx: ExprCtx, out_expr: &mut ExprId) -> Result<Option<(u8, ExprCtx)>, ParseError> {
if let Some(cmd) = pipe_src {
*out_expr = self.ast.push_expr(ExprNode::Getline { target, source: Some(cmd), is_pipe: true }, line, PREC_PIPE_GET);
return Ok(None);
}
if matches!(self.cur.kind, TokKind::Lt) {
if self.safe_mode {
return Err(ParseError { line: self.cur.line, msg: Str::lit("getline < file is unsafe"), safe: true });
}
let _ = self.advance()?;
push_pratt(frames, PrattFrame::GetlineSrc { target, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
return Ok(Some((BP_CAT_L, ctx)));
}
*out_expr = self.ast.push_expr(ExprNode::Getline { target, source: None, is_pipe: false }, line, PREC_ATOM);
Ok(None)
}
}

impl Parser {
pub(crate) fn begin_getline_tail(&mut self, frames: &mut Vec<PrattFrame>, line: u32, pipe_src: Option<ExprId>, min_bp: u8, ctx: ExprCtx, out_expr: &mut ExprId) -> Result<Option<(u8, ExprCtx)>, ParseError> {
if matches!(self.cur.kind, TokKind::Dollar) {
let _ = self.advance()?;
push_pratt(frames, PrattFrame::GetlineField { line, pipe_src, outer_bp: min_bp, outer_ctx: ctx }, line)?;
return Ok(Some((BP_FIELD_R, ctx)));
}
if is_plain_ident(&self.cur) {
let vtok: Token = self.advance()?;
let vline: u32 = vtok.line;
let vname = &vtok.text;
if matches!(self.cur.kind, TokKind::LBracket) {
let bline: u32 = self.cur.line;
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RBracket) {
return Err(ParseError { line: bline, msg: Str::lit("syntax error: empty subscript in getline"), safe: false });
}
push_pratt(frames, PrattFrame::GetlineIndex { arr_name: rt::owned(&vname), line, pipe_src, keys: Vec::new(), outer_bp: min_bp, outer_ctx: ctx }, line)?;
return Ok(Some((0, ExprCtx::Full)));
}
let target: ExprId = self.ast.push_expr(ExprNode::Var(rt::owned(&vname)), vline, PREC_ATOM);
return self.finish_getline_target(frames, line, Some(target), pipe_src, min_bp, ctx, out_expr);
}
self.finish_getline_target(frames, line, None, pipe_src, min_bp, ctx, out_expr)
}
}

impl Parser {
pub(crate) fn begin_call(&mut self, frames: &mut Vec<PrattFrame>, kind: CallKind, line: u32, min_bp: u8, ctx: ExprCtx, out_expr: &mut ExprId) -> Result<bool, ParseError> {
let _ = self.advance()?; // consume `(`
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RParen) {
let _ = self.advance()?;
*out_expr = self.finish_call(kind, Vec::new(), line)?;
return Ok(false);
}
push_pratt(frames, PrattFrame::Call { kind, line, args: Vec::new(), outer_bp: min_bp, outer_ctx: ctx }, line)?;
Ok(true)
}
}

impl Parser {
pub(crate) fn push_bin(&mut self, frames: &mut Vec<PrattFrame>, op: BinOp, prec: u8, cur_expr: ExprId, line: u32, rhs_assign: bool, outer_bp: u8, outer_ctx: ExprCtx) -> Result<(), ParseError> {
let lhs: ExprId = self.promote_regex(cur_expr);
push_pratt(frames, PrattFrame::Binary { op, prec, lhs, line, rhs_assign, outer_bp, outer_ctx }, line)
}
}

impl Parser {
pub(crate) fn parse_expr_engine(&mut self, seed: Option<ExprId>, init_bp: u8, init_ctx: ExprCtx) -> Result<ExprId, ParseError> {
let mut frames: Vec<PrattFrame> = Vec::new();
let mut min_bp: u8 = init_bp;
let mut ctx: ExprCtx = init_ctx;
let mut cur_expr: ExprId = match seed {
Some(id) => id,
None => ExprId { raw: 0 },
};
let mut want_prefix: bool = matches!(seed, None);
loop {
if want_prefix {
let line: u32 = self.cur.line;
match self.cur.kind {
TokKind::Number => {
let tok: Token = self.advance()?;
cur_expr = self.ast.push_expr(ExprNode::NumLit(tok.num), line, PREC_ATOM);
want_prefix = false;
},
TokKind::String => {
let tok: Token = self.advance()?;
cur_expr = self.ast.push_expr(ExprNode::StrLit(tok.raw), line, PREC_ATOM);
want_prefix = false;
},
TokKind::Slash | TokKind::SlashEq => {
cur_expr = self.parse_slash_regex()?;
want_prefix = false;
},
TokKind::FuncCallIdent => {
let tok: Token = self.advance()?;
let name = &tok.text;
let kind: CallKind = match classify_builtin_name(name) {
Some(bfn) => CallKind::Builtin(bfn),
None => CallKind::User(rt::owned(&name)),
};
if self.begin_call(&mut frames, kind, line, min_bp, ctx, &mut cur_expr)? {
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
want_prefix = false;
}
},
TokKind::Ident => {
let tok: Token = self.advance()?;
let name = &tok.text;
match classify_builtin_name(name) {
Some(bfn) => {
if matches!(self.cur.kind, TokKind::LParen) {
if self.begin_call(&mut frames, CallKind::Builtin(bfn), line, min_bp, ctx, &mut cur_expr)? {
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
want_prefix = false;
}
} else if matches!(bfn, BuiltinFn::Length) {
cur_expr = self.build_builtin_call(BuiltinFn::Length, Vec::new(), line)?;
want_prefix = false;
} else {
return Err(ParseError { line, msg: rt::text(&[&"syntax error: builtin '", &name, &"' requires '('"]), safe: false });
}
},
None => {
if matches!(self.cur.kind, TokKind::LBracket) {
let bline: u32 = self.cur.line;
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RBracket) {
return Err(ParseError { line: bline, msg: Str::lit("syntax error: empty subscript"), safe: false });
}
push_pratt(&mut frames, PrattFrame::Index { arr_name: rt::owned(&name), line, keys: Vec::new(), outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
cur_expr = self.ast.push_expr(ExprNode::Var(rt::owned(&name)), line, PREC_ATOM);
want_prefix = false;
}
},
}
},
TokKind::LParen => {
let _ = self.advance()?;
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::RParen) {
return Err(ParseError { line, msg: Str::lit("syntax error: empty parentheses '()'"), safe: false });
}
push_pratt(&mut frames, PrattFrame::Paren { line, items: Vec::new(), outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
},
TokKind::Dollar => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Field { line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_FIELD_R;
want_prefix = true;
},
TokKind::Bang => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Unary { op: UnOp::Not, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_UNARY_R;
want_prefix = true;
},
TokKind::Plus => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Unary { op: UnOp::Plus, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_UNARY_R;
want_prefix = true;
},
TokKind::Minus => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Unary { op: UnOp::Neg, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_UNARY_R;
want_prefix = true;
},
TokKind::PlusPlus => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::PreIncr { kind: IncrKind::PreInc, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_PRE_INC_R;
want_prefix = true;
},
TokKind::MinusMinus => {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::PreIncr { kind: IncrKind::PreDec, line, outer_bp: min_bp, outer_ctx: ctx }, line)?;
min_bp = BP_PRE_INC_R;
want_prefix = true;
},
TokKind::KwGetline => {
if self.ast.posix_mode && matches!(ctx, ExprCtx::PrintArg) {
return Err(ParseError { line, msg: Str::lit("syntax error: getline requires parentheses in print under --posix"), safe: false });
}
let _ = self.advance()?;
match self.begin_getline_tail(&mut frames, line, None, min_bp, ctx, &mut cur_expr)? {
Some((nbp, nctx)) => {
min_bp = nbp;
ctx = nctx;
want_prefix = true;
},
None => {
want_prefix = false;
},
}
},
TokKind::Eof => return Err(ParseError { line, msg: Str::lit("syntax error: unexpected end of input in expression"), safe: false }),
_ => return Err(ParseError { line, msg: Str::lit("syntax error: expected expression"), safe: false }),
}
continue;
}
// Infix / postfix dispatch (`want_prefix == false`).
let tk: TokKind = self.cur.kind;
let tl: u32 = self.cur.line;
if (matches!(tk, TokKind::PlusPlus) || matches!(tk, TokKind::MinusMinus)) && BP_POST_INC_L >= min_bp && is_lvalue_expr(&self.ast, cur_expr) {
let ik: IncrKind = if matches!(tk, TokKind::PlusPlus) {
IncrKind::PostInc
} else {
IncrKind::PostDec
};
let _ = self.advance()?;
cur_expr = self.ast.push_expr(ExprNode::Incr { kind: ik, target: cur_expr }, tl, PREC_INCR);
continue;
}
if matches!(tk, TokKind::Caret) && BP_POW_L >= min_bp {
let _ = self.advance()?;
self.push_bin(&mut frames, BinOp::Pow, PREC_POW, cur_expr, tl, false, min_bp, ctx)?;
min_bp = BP_POW_R;
want_prefix = true;
continue;
}
if BP_MUL_L >= min_bp {
if let Some(op) = mul_op_of(tk) {
let _ = self.advance()?;
self.push_bin(&mut frames, op, PREC_MUL, cur_expr, tl, false, min_bp, ctx)?;
min_bp = BP_MUL_R;
want_prefix = true;
continue;
}
}
if BP_ADD_L >= min_bp {
if let Some(op) = add_op_of(tk) {
let _ = self.advance()?;
self.push_bin(&mut frames, op, PREC_ADD, cur_expr, tl, false, min_bp, ctx)?;
min_bp = BP_ADD_R;
want_prefix = true;
continue;
}
}
if BP_CAT_L >= min_bp && can_start_concat(tk) {
self.push_bin(&mut frames, BinOp::Concat, PREC_CAT, cur_expr, tl, false, min_bp, ctx)?;
min_bp = BP_CAT_R;
want_prefix = true;
continue;
}
if matches!(ctx, ExprCtx::Full) && matches!(tk, TokKind::Pipe) && BP_PIPE_GET_L >= min_bp {
if matches!(self.peek_kind()?, TokKind::KwGetline) {
if self.safe_mode {
return Err(ParseError { line: tl, msg: Str::lit("cmd | getline is unsafe"), safe: true });
}
let cmd: ExprId = self.promote_regex(cur_expr);
let _ = self.advance()?; // `|`
let _ = self.advance()?; // `getline`
if let Some((nbp, nctx)) = self.begin_getline_tail(&mut frames, tl, Some(cmd), min_bp, ctx, &mut cur_expr)? {
min_bp = nbp;
ctx = nctx;
want_prefix = true;
}
continue;
}
}
if BP_REL_L >= min_bp {
if let Some(rop) = rel_op_of(tk, ctx, self.ast.posix_mode) {
let lhs: ExprId = self.promote_regex(cur_expr);
if self.ast.expr_prec[lhs.raw as u64 as usize] == PREC_REL {
return Err(ParseError { line: tl, msg: Str::lit("syntax error: relational operators cannot be chained"), safe: false });
}
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Rel { op: rop, lhs, line: tl, rhs_assign: true, outer_bp: min_bp, outer_ctx: ctx }, tl)?;
min_bp = BP_REL_R;
want_prefix = true;
continue;
}
}
if (matches!(tk, TokKind::Tilde) || matches!(tk, TokKind::NotTilde)) && BP_MATCH_L >= min_bp {
let op: BinOp = if matches!(tk, TokKind::Tilde) {
BinOp::Match
} else {
BinOp::NotMatch
};
let _ = self.advance()?;
self.push_bin(&mut frames, op, PREC_MATCH, cur_expr, tl, true, min_bp, ctx)?;
min_bp = BP_MATCH_R;
want_prefix = true;
continue;
}
if matches!(tk, TokKind::KwIn) && BP_IN_L >= min_bp {
let _ = self.advance()?;
let arr_name: Str = self.expect_array_ident("syntax error: expected array name after 'in'")?;
let lhs: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::InArray { keys: vec![lhs], arr_name }, tl, PREC_IN);
continue;
}
if matches!(tk, TokKind::AndAnd) && BP_AND_L >= min_bp {
let _ = self.advance()?;
self.skip_newlines()?;
self.push_bin(&mut frames, BinOp::And, PREC_AND, cur_expr, tl, true, min_bp, ctx)?;
min_bp = BP_AND_R;
want_prefix = true;
continue;
}
if matches!(tk, TokKind::OrOr) && BP_OR_L >= min_bp {
let _ = self.advance()?;
self.skip_newlines()?;
self.push_bin(&mut frames, BinOp::Or, PREC_OR, cur_expr, tl, true, min_bp, ctx)?;
min_bp = BP_OR_R;
want_prefix = true;
continue;
}
if matches!(tk, TokKind::Quest) && BP_TERN_L >= min_bp {
let _ = self.advance()?;
if !self.ast.posix_mode {
self.skip_newlines()?;
}
let cond: ExprId = self.promote_regex(cur_expr);
push_pratt(&mut frames, PrattFrame::TernaryThen { cond, line: tl, outer_bp: min_bp, outer_ctx: ctx }, tl)?;
min_bp = 0;
want_prefix = true;
continue;
}
if BP_ASSIGN_L >= min_bp {
if let Some(aop) = assign_op_of(tk) {
if !is_lvalue_expr(&self.ast, cur_expr) {
return Err(ParseError { line: tl, msg: Str::lit("syntax error: invalid assignment target"), safe: false });
}
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Assign { op: aop, target: cur_expr, line: tl, outer_bp: min_bp, outer_ctx: ctx }, tl)?;
min_bp = BP_ASSIGN_R;
want_prefix = true;
continue;
}
}
// Locked rule 3: RHS assignment (`a == b = 1`, `a ~ b = 1`, `a || b = 1`, `a && b = 1`, `a ? b : c = 2`).
if frame_allows_rhs_assign(&frames) {
if let Some(aop) = assign_op_of(tk) {
if is_lvalue_expr(&self.ast, cur_expr) {
let _ = self.advance()?;
push_pratt(&mut frames, PrattFrame::Assign { op: aop, target: cur_expr, line: tl, outer_bp: min_bp, outer_ctx: ctx }, tl)?;
min_bp = BP_ASSIGN_R;
want_prefix = true;
continue;
}
}
}
// Reduce completed sub-expression into the enclosing Pratt frame.
let Some(frame) = pop_pratt(&mut frames) else {
return Ok(self.promote_regex(cur_expr));
};
match frame {
PrattFrame::Unary { op, line, outer_bp, outer_ctx } => {
let operand: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Unary { op, expr: operand }, line, PREC_UNARY);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::PreIncr { kind, line, outer_bp, outer_ctx } => {
if !is_lvalue_expr(&self.ast, cur_expr) {
return Err(ParseError { line, msg: Str::lit("syntax error: invalid increment/decrement operand"), safe: false });
}
cur_expr = self.ast.push_expr(ExprNode::Incr { kind, target: cur_expr }, line, PREC_INCR);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::Field { line, outer_bp, outer_ctx } => {
let inner: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Field(inner), line, PREC_FIELD);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::Binary { op, prec, lhs, line, rhs_assign: _, outer_bp, outer_ctx } => {
let rhs: ExprId = if matches!(op, BinOp::Match) || matches!(op, BinOp::NotMatch) {
cur_expr
} else {
self.promote_regex(cur_expr)
};
cur_expr = self.ast.push_expr(ExprNode::Binary { op, lhs, rhs }, line, prec);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::Rel { op, lhs, line, rhs_assign: _, outer_bp, outer_ctx } => {
let rhs: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Rel { op, lhs, rhs }, line, PREC_REL);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::Assign { op, target, line, outer_bp, outer_ctx } => {
let rhs: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Assign { op, target, rhs }, line, PREC_ASSIGN);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::TernaryThen { cond, line, outer_bp, outer_ctx } => {
let _ = self.expect(TokKind::Colon, "':'")?;
if !self.ast.posix_mode {
self.skip_newlines()?;
}
let then_e: ExprId = self.promote_regex(cur_expr);
frames.push(PrattFrame::TernaryElse { cond, then_e, line, rhs_assign: true, outer_bp, outer_ctx });
min_bp = BP_TERN_R;
ctx = outer_ctx;
want_prefix = true;
},
PrattFrame::TernaryElse { cond, then_e, line, rhs_assign: _, outer_bp, outer_ctx } => {
let else_e: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Ternary { cond, then_e, else_e }, line, PREC_TERNARY);
min_bp = outer_bp;
ctx = outer_ctx;
},
PrattFrame::Paren { line, mut items, outer_bp, outer_ctx } => {
items.push(self.promote_regex(cur_expr));
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
frames.push(PrattFrame::Paren { line, items, outer_bp, outer_ctx });
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
let _ = self.expect(TokKind::RParen, "')'")?;
min_bp = outer_bp;
ctx = outer_ctx;
if items.len() == 1 {
cur_expr = self.ast.push_expr(ExprNode::Group(items[0]), line, PREC_ATOM);
} else {
let _ = self.expect(TokKind::KwIn, "'in'")?;
let arr_name: Str = self.expect_array_ident("syntax error: expected array name after 'in'")?;
cur_expr = self.ast.push_expr(ExprNode::InArray { keys: items, arr_name }, line, PREC_IN);
}
}
},
PrattFrame::Index { arr_name, line, mut keys, outer_bp, outer_ctx } => {
keys.push(self.promote_regex(cur_expr));
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
frames.push(PrattFrame::Index { arr_name, line, keys, outer_bp, outer_ctx });
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
let _ = self.expect(TokKind::RBracket, "']'")?;
min_bp = outer_bp;
ctx = outer_ctx;
cur_expr = self.ast.push_expr(ExprNode::Index { arr_name, keys }, line, PREC_ATOM);
}
},
PrattFrame::Call { kind, line, mut args, outer_bp, outer_ctx } => {
let norm: ExprId = self.normalize_call_arg(&kind, args.len() as u64, cur_expr)?;
args.push(norm);
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
frames.push(PrattFrame::Call { kind, line, args, outer_bp, outer_ctx });
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
let _ = self.expect(TokKind::RParen, "')'")?;
min_bp = outer_bp;
ctx = outer_ctx;
cur_expr = self.finish_call(kind, args, line)?;
}
},
PrattFrame::GetlineField { line, pipe_src, outer_bp, outer_ctx } => {
let inner: ExprId = self.promote_regex(cur_expr);
let target: ExprId = self.ast.push_expr(ExprNode::Field(inner), line, PREC_FIELD);
min_bp = outer_bp;
ctx = outer_ctx;
if let Some((nbp, nctx)) = self.finish_getline_target(&mut frames, line, Some(target), pipe_src, min_bp, ctx, &mut cur_expr)? {
min_bp = nbp;
ctx = nctx;
want_prefix = true;
}
},
PrattFrame::GetlineIndex { arr_name, line, pipe_src, mut keys, outer_bp, outer_ctx } => {
keys.push(self.promote_regex(cur_expr));
self.skip_newlines()?;
if matches!(self.cur.kind, TokKind::Comma) {
let _ = self.advance()?;
self.skip_newlines()?;
frames.push(PrattFrame::GetlineIndex { arr_name, line, pipe_src, keys, outer_bp, outer_ctx });
min_bp = 0;
ctx = ExprCtx::Full;
want_prefix = true;
} else {
let _ = self.expect(TokKind::RBracket, "']'")?;
let target: ExprId = self.ast.push_expr(ExprNode::Index { arr_name, keys }, line, PREC_ATOM);
min_bp = outer_bp;
ctx = outer_ctx;
if let Some((nbp, nctx)) = self.finish_getline_target(&mut frames, line, Some(target), pipe_src, min_bp, ctx, &mut cur_expr)? {
min_bp = nbp;
ctx = nctx;
want_prefix = true;
}
}
},
PrattFrame::GetlineSrc { target, line, outer_bp, outer_ctx } => {
let src_e: ExprId = self.promote_regex(cur_expr);
cur_expr = self.ast.push_expr(ExprNode::Getline { target, source: Some(src_e), is_pipe: false }, line, PREC_ATOM);
min_bp = outer_bp;
ctx = outer_ctx;
},
}
}
}
}
