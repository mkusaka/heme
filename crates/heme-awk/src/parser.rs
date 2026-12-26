//! Parser. Both expressions and statements use explicit stacks, so nesting is bounded by
//! `MAX_DEPTH` and never by the native stack.
//!
//! The grammar follows POSIX with these choices: comparisons do not chain, matches do,
//! an assignment may follow the operator of a comparison, match, logical operator or
//! conditional (`a == b = 1`), and `print a | getline` is an output pipe.

use std::rc::Rc;

use crate::ast::*;
use crate::lexer::{Lexer, ParseError, Tok, Token, err};
use crate::regex::{self, Regex};

#[cfg(test)]
#[path = "tests/parser.rs"]
mod ported;

const MAX_DEPTH: usize = 65_536;

type Res<T> = Result<T, ParseError>;

// Binding powers, lowest first. Left operands bind with `_L`, right operands with `_R`.
const ASSIGN_L: u8 = 2;
const ASSIGN_R: u8 = 1;
const COND_L: u8 = 4;
const COND_R: u8 = 3;
const OR_L: u8 = 6;
const AND_L: u8 = 8;
const IN_L: u8 = 10;
const MATCH_L: u8 = 12;
const REL_L: u8 = 14;
const PIPE_L: u8 = 16;
const CAT_L: u8 = 18;
const ADD_L: u8 = 20;
const MUL_L: u8 = 22;
const UNARY_R: u8 = 24;
const POW_R: u8 = 25;
const POW_L: u8 = 26;
const POST_L: u8 = 29;
/// The operand of `$`, `++` and `--` is a bare primary.
const PRIMARY_R: u8 = 30;

/// Precedence tag that only needs to tell unparenthesized comparisons apart.
const PREC_REL: u8 = 1;

#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    Full,
    /// Inside unparenthesized `print` arguments, where `>` redirects.
    Print,
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Begin,
    Rule,
    End,
    Func,
}

enum Callee {
    Builtin(Func),
    User(Name),
}

/// What to do once the operand being parsed is complete.
enum Pending {
    Unary(UnOp),
    PreIncr(Incr),
    Field,
    Binary(BinOp, ExprId, bool),
    Rel(RelOp, ExprId),
    Assign(Option<ArithOp>, ExprId),
    Then(ExprId),
    Else(ExprId, ExprId),
    Paren(Vec<ExprId>),
    Index(Name, Vec<ExprId>),
    Call(Callee, Vec<ExprId>),
    GetlineField(Option<ExprId>),
    GetlineIndex(Name, Option<ExprId>, Vec<ExprId>),
    GetlineSource(Option<ExprId>),
}

/// A pending operation with the context to restore after it.
struct Frame {
    what: Pending,
    line: u32,
    bp: u8,
    ctx: Ctx,
}

enum StmtFrame {
    Block(Vec<StmtId>),
    Then(ExprId),
    Else(ExprId, StmtId),
    While(ExprId),
    Do,
    For(Option<StmtId>, Option<ExprId>, Option<StmtId>),
    ForIn(Name, Name),
}

pub struct Parser<'a> {
    lx: Lexer<'a>,
    cur: Token,
    ast: Ast,
    regexes: Vec<Rc<Regex>>,
    utf8: bool,
    posix: bool,
    safe: bool,
    block: Block,
    loops: usize,
}

/// Operand state of the expression engine: `(binding power, context)` when another operand
/// must be parsed next.
type Next = Option<(u8, Ctx)>;

pub fn parse(src: &[u8], posix: bool, utf8: bool, safe: bool) -> Res<(Ast, Vec<Rc<Regex>>)> {
    let mut lx = Lexer {
        src,
        pos: 0,
        line: 1,
        posix,
    };
    let cur = lx.next()?;
    let mut p = Parser {
        lx,
        cur,
        ast: Ast::default(),
        regexes: vec![],
        utf8,
        posix,
        safe,
        block: Block::Rule,
        loops: 0,
    };
    p.program()?;
    Ok((p.ast, p.regexes))
}

impl Parser<'_> {
    fn advance(&mut self) -> Res<Token> {
        let next = self.lx.next()?;
        Ok(std::mem::replace(&mut self.cur, next))
    }

    fn is(&self, p: &str) -> bool {
        matches!(self.cur.tok, Tok::P(q) if q == p)
    }

    fn is_newline(&self) -> bool {
        self.cur.tok == Tok::Newline
    }

    fn eat(&mut self, p: &str) -> Res<bool> {
        let hit = self.is(p);
        if hit {
            self.advance()?;
        }
        Ok(hit)
    }

    fn skip_newlines(&mut self) -> Res<()> {
        while self.is_newline() {
            self.advance()?;
        }
        Ok(())
    }

    fn skip_separators(&mut self) -> Res<()> {
        while self.is_newline() || self.is(";") {
            self.advance()?;
        }
        Ok(())
    }

    fn expect(&mut self, p: &str) -> Res<()> {
        if self.eat(p)? {
            return Ok(());
        }
        err(self.cur.line, format!("syntax error: expected '{p}'"))
    }

    fn unsafe_op<T>(&self, line: u32, what: &str) -> Res<T> {
        Err(ParseError {
            line,
            msg: format!("{what} is unsafe"),
            safe: true,
        })
    }

    /// A variable name, which excludes builtin function names.
    fn plain_ident(&self) -> Option<&str> {
        match &self.cur.tok {
            Tok::Ident(s) if Func::from_name(s).is_none() => Some(s),
            _ => None,
        }
    }

    fn take_ident(&mut self) -> Res<Option<Name>> {
        let Some(s) = self.plain_ident() else {
            return Ok(None);
        };
        let s = s.to_string();
        self.advance()?;
        Ok(Some(self.ast.intern(&s)))
    }

    fn array_ident(&mut self, msg: &str) -> Res<Name> {
        let line = self.cur.line;
        match self.take_ident()? {
            Some(n) => Ok(n),
            None => err(line, msg),
        }
    }

    // ---- Program ----

    fn program(&mut self) -> Res<()> {
        self.skip_separators()?;
        while self.cur.tok != Tok::Eof {
            if self.is("BEGIN") || self.is("END") {
                let begin = self.is("BEGIN");
                self.advance()?;
                self.skip_newlines()?;
                if !self.is("{") {
                    let kw = if begin { "BEGIN" } else { "END" };
                    return err(self.cur.line, format!("expected '{{' after {kw}"));
                }
                self.block = if begin { Block::Begin } else { Block::End };
                let body = self.statement()?;
                self.block = Block::Rule;
                if begin {
                    self.ast.begins.push(body);
                } else {
                    self.ast.ends.push(body);
                }
            } else if self.is("function") {
                self.function()?;
            } else if self.is("{") {
                let action = Some(self.statement()?);
                self.ast.rules.push(Rule {
                    pat: Pattern::Always,
                    action,
                });
            } else {
                let first = self.expr(Ctx::Full)?;
                let (pat, msg) = if self.eat(",")? {
                    self.skip_newlines()?;
                    let last = self.expr(Ctx::Full)?;
                    (Pattern::Range(first, last), "syntax error in range rule")
                } else {
                    (Pattern::Single(first), "syntax error after pattern")
                };
                let action = if self.is("{") {
                    Some(self.statement()?)
                } else if self.is_newline() || self.is(";") || self.cur.tok == Tok::Eof {
                    None
                } else {
                    return err(self.cur.line, msg);
                };
                self.ast.rules.push(Rule { pat, action });
            }
            self.skip_separators()?;
        }
        Ok(())
    }

    fn function(&mut self) -> Res<()> {
        let line = self.advance()?.line;
        let name = match &self.cur.tok {
            Tok::Ident(s) | Tok::FuncIdent(s) => s.clone(),
            _ => return err(line, "syntax error: expected function name"),
        };
        self.advance()?;
        if Func::from_name(&name).is_some() {
            return err(
                line,
                format!("syntax error: can't redefine builtin '{name}'"),
            );
        }
        if is_reserved(&name) {
            return err(
                line,
                format!("syntax error: function name '{name}' collides with special variable"),
            );
        }
        let id = self.ast.intern(&name);
        if self.ast.funcs.iter().any(|f| f.name == id) {
            return err(
                line,
                format!("can't define function '{name}' more than once"),
            );
        }
        self.expect("(")?;
        self.skip_newlines()?;
        let mut params = vec![];
        while !self.is(")") {
            let line = self.cur.line;
            let Tok::Ident(p) = &self.cur.tok else {
                return err(line, format!("syntax error in parameter list of '{name}'"));
            };
            let p = p.clone();
            self.advance()?;
            if p == name {
                return err(
                    line,
                    format!("'{p}' is both function name and parameter name"),
                );
            }
            if is_reserved(&p) {
                return err(
                    line,
                    format!("function '{name}': cannot use special variable '{p}' as parameter"),
                );
            }
            if Func::from_name(&p).is_some() {
                return err(
                    line,
                    format!("function '{name}': cannot use builtin '{p}' as parameter"),
                );
            }
            let pid = self.ast.intern(&p);
            if params.contains(&pid) {
                return err(line, format!("function '{name}': duplicate argument '{p}'"));
            }
            if params.len() >= MAX_DEPTH {
                return err(
                    line,
                    format!("function '{name}': parameter count exceeds limit"),
                );
            }
            params.push(pid);
            self.skip_newlines()?;
            if !self.eat(",")? {
                break;
            }
            self.skip_newlines()?;
            if self.is(")") {
                return err(
                    self.cur.line,
                    format!("syntax error in parameter list of '{name}'"),
                );
            }
        }
        self.expect(")")?;
        self.skip_newlines()?;
        if !self.is("{") {
            return err(
                self.cur.line,
                format!("expected '{{' for function body of '{name}'"),
            );
        }
        self.block = Block::Func;
        let body = self.statement()?;
        self.block = Block::Rule;
        self.ast.funcs.push(FnDef {
            name: id,
            params,
            body,
        });
        Ok(())
    }

    // ---- Statements ----

    fn ends_statement(&self) -> bool {
        self.is_newline() || self.is(";") || self.is("}") || self.cur.tok == Tok::Eof
    }

    fn terminator(&mut self) -> Res<()> {
        if self.is_newline() || self.is(";") {
            self.advance()?;
            return self.skip_newlines();
        }
        if self.is("}") || self.cur.tok == Tok::Eof {
            return Ok(());
        }
        err(
            self.cur.line,
            if self.is(")") {
                "syntax error: extra ')'"
            } else {
                "syntax error: expected statement terminator"
            },
        )
    }

    fn condition(&mut self) -> Res<ExprId> {
        self.expect("(")?;
        self.skip_newlines()?;
        let cond = self.expr(Ctx::Full)?;
        self.skip_newlines()?;
        self.expect(")")?;
        Ok(cond)
    }

    /// Parses one statement, usually a braced block, with an explicit stack.
    fn statement(&mut self) -> Res<StmtId> {
        let mut frames: Vec<(StmtFrame, u32)> = vec![];
        'open: loop {
            self.skip_newlines()?;
            let line = self.cur.line;
            let kw = match self.cur.tok {
                Tok::P(p) => p,
                Tok::Eof => return err(line, "syntax error: unexpected end of input"),
                _ => "",
            };
            let open = match kw {
                "{" => {
                    self.advance()?;
                    self.skip_newlines()?;
                    if !self.is("}") {
                        Some(StmtFrame::Block(vec![]))
                    } else {
                        None
                    }
                }
                "if" => {
                    self.advance()?;
                    Some(StmtFrame::Then(self.condition()?))
                }
                "while" => {
                    self.advance()?;
                    let cond = self.condition()?;
                    self.loops += 1;
                    Some(StmtFrame::While(cond))
                }
                "do" => {
                    self.advance()?;
                    self.loops += 1;
                    Some(StmtFrame::Do)
                }
                "for" => {
                    let f = self.for_header()?;
                    self.loops += 1;
                    Some(f)
                }
                _ => None,
            };
            if let Some(f) = open {
                if frames.len() >= MAX_DEPTH {
                    return err(line, "statement nesting exceeds limit");
                }
                frames.push((f, line));
                continue;
            }
            let mut done = match kw {
                "{" => {
                    self.advance()?;
                    self.ast.push_stmt(Stmt::Block(vec![]), line)
                }
                ";" => {
                    self.advance()?;
                    self.ast.push_stmt(Stmt::Empty, line)
                }
                "break" | "continue" | "next" | "nextfile" => {
                    self.advance()?;
                    let s = match kw {
                        "break" | "continue" if self.loops == 0 => {
                            return err(line, format!("{kw} illegal outside of loops"));
                        }
                        "break" => Stmt::Break,
                        "continue" => Stmt::Continue,
                        _ => {
                            let from = match self.block {
                                Block::Begin => "BEGIN",
                                Block::End => "END",
                                _ => "",
                            };
                            if !from.is_empty() {
                                let msg = format!("illegal next or nextfile from {from}");
                                return err(line, msg);
                            }
                            if kw == "next" {
                                Stmt::Next
                            } else {
                                Stmt::Nextfile
                            }
                        }
                    };
                    self.terminator()?;
                    self.ast.push_stmt(s, line)
                }
                "exit" | "return" => {
                    self.advance()?;
                    if kw == "return" && self.block != Block::Func {
                        return err(line, "return not in function");
                    }
                    let e = if self.ends_statement() {
                        None
                    } else {
                        Some(self.expr(Ctx::Full)?)
                    };
                    self.terminator()?;
                    let s = if kw == "exit" {
                        Stmt::Exit(e)
                    } else {
                        Stmt::Return(e)
                    };
                    self.ast.push_stmt(s, line)
                }
                "function" => return err(line, "illegal nested function"),
                "BEGIN" | "END" => {
                    return err(line, "syntax error: illegal BEGIN/END inside block");
                }
                "}" => return err(line, "syntax error: unexpected '}'"),
                _ => {
                    let s = self.simple_statement(false)?;
                    self.terminator()?;
                    s
                }
            };
            // Close every construct that `done` completes.
            loop {
                let Some((frame, line)) = frames.pop() else {
                    return Ok(done);
                };
                let s = match frame {
                    StmtFrame::Block(mut v) => {
                        v.push(done);
                        self.skip_newlines()?;
                        if self.is("}") {
                            self.advance()?;
                            Stmt::Block(v)
                        } else if self.cur.tok == Tok::Eof {
                            return err(line, "syntax error: unterminated '{'");
                        } else {
                            frames.push((StmtFrame::Block(v), line));
                            continue 'open;
                        }
                    }
                    StmtFrame::Then(cond) => {
                        self.skip_separators()?;
                        if self.eat("else")? {
                            frames.push((StmtFrame::Else(cond, done), line));
                            continue 'open;
                        }
                        Stmt::If(cond, done, None)
                    }
                    StmtFrame::Else(cond, then) => Stmt::If(cond, then, Some(done)),
                    StmtFrame::While(cond) => {
                        self.loops -= 1;
                        Stmt::While(cond, done)
                    }
                    StmtFrame::Do => {
                        self.loops -= 1;
                        self.skip_separators()?;
                        self.expect("while")?;
                        let cond = self.condition()?;
                        self.terminator()?;
                        Stmt::DoWhile(done, cond)
                    }
                    StmtFrame::For(init, cond, post) => {
                        self.loops -= 1;
                        Stmt::For(init, cond, post, done)
                    }
                    StmtFrame::ForIn(var, arr) => {
                        self.loops -= 1;
                        Stmt::ForIn(var, arr, done)
                    }
                };
                done = self.ast.push_stmt(s, line);
            }
        }
    }

    fn for_header(&mut self) -> Res<StmtFrame> {
        self.advance()?;
        self.expect("(")?;
        self.skip_newlines()?;
        if let Some(var) = self.plain_ident() {
            let var = var.to_string();
            let saved = self.lx;
            if self.lx.next()?.tok == Tok::P("in") {
                let arr = self.lx.next()?.tok;
                let mut close = self.lx.next()?.tok;
                while close == Tok::Newline {
                    close = self.lx.next()?.tok;
                }
                if let Tok::Ident(arr) = arr
                    && Func::from_name(&arr).is_none()
                    && close == Tok::P(")")
                {
                    self.cur = self.lx.next()?;
                    return Ok(StmtFrame::ForIn(
                        self.ast.intern(&var),
                        self.ast.intern(&arr),
                    ));
                }
            }
            self.lx = saved;
        }
        let init = if self.is(";") {
            None
        } else {
            Some(self.simple_statement(true)?)
        };
        self.expect(";")?;
        self.skip_newlines()?;
        let cond = if self.is(";") {
            None
        } else {
            Some(self.expr(Ctx::Full)?)
        };
        self.expect(";")?;
        self.skip_newlines()?;
        let post = if self.is(")") {
            None
        } else {
            Some(self.simple_statement(true)?)
        };
        self.skip_newlines()?;
        self.expect(")")?;
        Ok(StmtFrame::For(init, cond, post))
    }

    fn simple_statement(&mut self, in_for: bool) -> Res<StmtId> {
        let line = self.cur.line;
        if self.eat("delete")? {
            let arr = self.array_ident("syntax error: expected array name after delete")?;
            let bracket = self.cur.line;
            if !self.eat("[")? {
                return Ok(self.ast.push_stmt(Stmt::DeleteAll(arr), line));
            }
            self.skip_newlines()?;
            if self.is("]") {
                return err(bracket, "syntax error: empty subscript in delete");
            }
            let mut keys = vec![];
            loop {
                keys.push(self.expr(Ctx::Full)?);
                self.skip_newlines()?;
                if !self.eat(",")? {
                    break;
                }
                self.skip_newlines()?;
            }
            self.expect("]")?;
            return Ok(self.ast.push_stmt(Stmt::Delete(arr, keys), line));
        }
        if self.is("print") || self.is("printf") {
            let printf = self.is("printf");
            self.advance()?;
            return self.print(printf, line, in_for);
        }
        let e = self.expr(Ctx::Full)?;
        Ok(self.ast.push_stmt(Stmt::Expr(e), line))
    }

    fn ends_print(&self, in_for: bool) -> bool {
        self.ends_statement()
            || (in_for && self.is(")"))
            || self.is(">")
            || self.is(">>")
            || self.is("|")
    }

    fn print(&mut self, printf: bool, line: u32, in_for: bool) -> Res<StmtId> {
        let mut args = vec![];
        let mut more = true;
        if self.ends_print(in_for) {
            if printf {
                return err(line, "syntax error: printf requires a format string");
            }
            more = false;
        } else if self.is("(") {
            // `(a, b)` is an argument list, `(a) b` starts an expression.
            let open = self.cur.line;
            self.advance()?;
            self.skip_newlines()?;
            if self.is(")") {
                return err(open, "syntax error: empty argument list");
            }
            let mut items = vec![self.expr(Ctx::Full)?];
            self.skip_newlines()?;
            while self.eat(",")? {
                self.skip_newlines()?;
                items.push(self.expr(Ctx::Full)?);
                self.skip_newlines()?;
            }
            self.expect(")")?;
            if items.len() == 1 {
                let group = self.ast.push_expr(Expr::Group(items[0]), open, 0);
                if self.ends_print(in_for) {
                    args.push(group);
                    more = false;
                } else if self.is(",") {
                    args.push(group);
                } else {
                    args.push(self.expr_from(Some(group), Ctx::Print)?);
                }
            } else if self.eat("in")? {
                let arr = self.array_ident("syntax error: expected array name after 'in'")?;
                let e = self.ast.push_expr(Expr::In(items, arr), open, 0);
                args.push(self.expr_from(Some(e), Ctx::Print)?);
            } else {
                args = items;
                more = false;
            }
        } else {
            args.push(self.expr(Ctx::Print)?);
        }
        if more {
            while self.eat(",")? {
                self.skip_newlines()?;
                args.push(self.expr(Ctx::Print)?);
            }
            let compares = args
                .iter()
                .any(|a| matches!(self.ast.expr(*a), Expr::Rel(..)));
            if compares && (self.is(">") || self.is(">>")) {
                return err(
                    self.cur.line,
                    "comparison before print redirection requires parentheses",
                );
            }
        }
        let redir = match self.cur.tok {
            Tok::P(">") => Redir::Trunc,
            Tok::P(">>") => Redir::Append,
            Tok::P("|") => Redir::Pipe,
            _ => Redir::None,
        };
        let mut target = None;
        if redir != Redir::None {
            if self.safe {
                let op = ["", ">", ">>", "|"][redir as usize];
                return self.unsafe_op(self.cur.line, &format!("print {op}"));
            }
            self.advance()?;
            target = Some(self.expr(Ctx::Full)?);
        }
        let s = Stmt::Print {
            printf,
            args,
            redir,
            target,
        };
        Ok(self.ast.push_stmt(s, line))
    }

    // ---- Expressions ----

    fn is_lvalue(&self, e: ExprId) -> bool {
        matches!(
            self.ast.expr(e),
            Expr::Var(_) | Expr::Field(_) | Expr::Index(..)
        )
    }

    /// A regex literal used as a value means `$0 ~ /re/`.
    fn value(&mut self, e: ExprId) -> ExprId {
        if !matches!(self.ast.expr(e), Expr::Regex(_)) {
            return e;
        }
        let line = self.ast.info(e).line;
        let zero = self.ast.push_expr(Expr::Num(0.0), line, 0);
        let rec = self.ast.push_expr(Expr::Field(zero), line, 0);
        self.ast
            .push_expr(Expr::Binary(BinOp::Match, rec, e), line, 0)
    }

    fn regex_literal(&mut self) -> Res<ExprId> {
        let line = self.cur.line;
        let pat = self.lx.regex(self.cur.start, line)?;
        let known = self.ast.regexes.iter().position(|r| r.text == pat);
        let re = match known {
            Some(i) => Ok(self.regexes[i].clone()),
            None => Regex::new(&pat, self.utf8, self.posix, false).map(Rc::new),
        };
        let re = match re {
            Ok(re) => re,
            Err(regex::Error::Invalid(msg)) => return err(line, msg),
            Err(regex::Error::TooDeep) => {
                return err(line, "regular expression nesting too deep");
            }
            Err(regex::Error::TooBig) => return err(line, "regular expression exceeds budget"),
        };
        self.cur = self.lx.next()?;
        let id = self.regexes.len() as u32;
        self.ast.regexes.push(RegexLit {
            text: pat,
            line,
            bytes: re.bytes,
        });
        self.regexes.push(re);
        Ok(self.ast.push_expr(Expr::Regex(id), line, 0))
    }

    fn builtin(&mut self, f: Func, args: Vec<ExprId>, line: u32) -> Res<ExprId> {
        if f == Func::System && self.safe {
            return self.unsafe_op(line, "system");
        }
        let n = args.len();
        let bad = match f {
            Func::Rand if n != 0 => "function rand takes no arguments",
            Func::Length if n > 1 => "function length has too many arguments",
            Func::Srand | Func::Fflush if n > 1 => "builtin function takes at most 1 argument",
            Func::Cos
            | Func::Sin
            | Func::Exp
            | Func::Log
            | Func::Sqrt
            | Func::Int
            | Func::Tolower
            | Func::Toupper
            | Func::System
            | Func::Close
                if n != 1 =>
            {
                "builtin function expects 1 argument"
            }
            Func::Atan2 | Func::Index | Func::Match if n != 2 => {
                "builtin function expects 2 arguments"
            }
            Func::Substr if !(2..=3).contains(&n) => "substr expects 2 or 3 arguments",
            Func::Split if !(2..=3).contains(&n) => "split expects 2 or 3 arguments",
            Func::Split if !matches!(self.ast.expr(args[1]), Expr::Var(_)) => {
                "syntax error: second argument of split must be an array name"
            }
            Func::Sub | Func::Gsub if !(2..=3).contains(&n) => "sub/gsub expects 2 or 3 arguments",
            Func::Sub | Func::Gsub if n == 3 && !self.is_lvalue(args[2]) => {
                "syntax error: third argument of sub/gsub must be an lvalue"
            }
            Func::Sprintf if n == 0 => "sprintf requires at least 1 argument",
            _ => "",
        };
        if !bad.is_empty() {
            return err(line, bad);
        }
        Ok(self.ast.push_expr(Expr::Builtin(f, args), line, 0))
    }

    fn call(&mut self, callee: Callee, args: Vec<ExprId>, line: u32) -> Res<ExprId> {
        match callee {
            Callee::Builtin(f) => self.builtin(f, args, line),
            Callee::User(name) => Ok(self.ast.push_expr(Expr::Call(name, args), line, 0)),
        }
    }

    fn call_arg(&mut self, callee: &Callee, i: usize, e: ExprId) -> Res<ExprId> {
        if let Callee::Builtin(f) = callee {
            let is_regex = matches!(self.ast.expr(e), Expr::Regex(_));
            if is_regex && *f == Func::Index && i == 1 {
                return err(
                    self.ast.info(e).line,
                    "index() doesn't permit regular expressions",
                );
            }
            let takes_regex = matches!(
                (f, i),
                (Func::Sub | Func::Gsub, 0) | (Func::Match, 1) | (Func::Split, 2)
            );
            if takes_regex {
                return Ok(e);
            }
        }
        Ok(self.value(e))
    }

    fn expr(&mut self, ctx: Ctx) -> Res<ExprId> {
        self.expr_from(None, ctx)
    }

    /// Finishes `getline` after its target. Returns the operand to parse next, if any.
    fn getline_source(
        &mut self,
        frames: &mut Vec<Frame>,
        line: u32,
        target: Option<ExprId>,
        cmd: Option<ExprId>,
        (bp, ctx): (u8, Ctx),
        out: &mut ExprId,
    ) -> Res<Next> {
        if cmd.is_none() && self.is("<") {
            if self.safe {
                return self.unsafe_op(self.cur.line, "getline < file");
            }
            self.advance()?;
            let what = Pending::GetlineSource(target);
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Some((CAT_L, ctx)));
        }
        let e = Expr::Getline {
            target,
            source: cmd,
            pipe: cmd.is_some(),
        };
        *out = self.ast.push_expr(e, line, 0);
        Ok(None)
    }

    /// Parses the optional target after `getline`.
    fn getline(
        &mut self,
        frames: &mut Vec<Frame>,
        line: u32,
        cmd: Option<ExprId>,
        (bp, ctx): (u8, Ctx),
        out: &mut ExprId,
    ) -> Res<Next> {
        if self.eat("$")? {
            let what = Pending::GetlineField(cmd);
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Some((PRIMARY_R, ctx)));
        }
        let var_line = self.cur.line;
        let Some(name) = self.take_ident()? else {
            return self.getline_source(frames, line, None, cmd, (bp, ctx), out);
        };
        let bracket = self.cur.line;
        if self.eat("[")? {
            self.skip_newlines()?;
            if self.is("]") {
                return err(bracket, "syntax error: empty subscript in getline");
            }
            let what = Pending::GetlineIndex(name, cmd, vec![]);
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Some((0, Ctx::Full)));
        }
        let var = self.ast.push_expr(Expr::Var(name), var_line, 0);
        self.getline_source(frames, line, Some(var), cmd, (bp, ctx), out)
    }

    /// Parses one operand prefix. Returns the state for the next operand, or `None` when
    /// `out` holds a finished primary.
    fn prefix(&mut self, frames: &mut Vec<Frame>, bp: u8, ctx: Ctx, out: &mut ExprId) -> Res<Next> {
        let line = self.cur.line;
        let frame = |what| Frame {
            what,
            line,
            bp,
            ctx,
        };
        let op = match &self.cur.tok {
            Tok::Number(v) => {
                let e = Expr::Num(*v);
                self.advance()?;
                *out = self.ast.push_expr(e, line, 0);
                return Ok(None);
            }
            Tok::Str(_) => {
                if let Tok::Str(s) = self.advance()?.tok {
                    *out = self.ast.push_expr(Expr::Str(s), line, 0);
                }
                return Ok(None);
            }
            Tok::Ident(name) | Tok::FuncIdent(name) => {
                let name = name.clone();
                let direct = matches!(self.cur.tok, Tok::FuncIdent(_));
                self.advance()?;
                let callee = match Func::from_name(&name) {
                    Some(f) if self.is("(") => Callee::Builtin(f),
                    Some(Func::Length) => {
                        *out = self.builtin(Func::Length, vec![], line)?;
                        return Ok(None);
                    }
                    Some(_) => {
                        return err(line, format!("syntax error: builtin '{name}' requires '('"));
                    }
                    None if direct => Callee::User(self.ast.intern(&name)),
                    None => {
                        let id = self.ast.intern(&name);
                        let bracket = self.cur.line;
                        if !self.eat("[")? {
                            *out = self.ast.push_expr(Expr::Var(id), line, 0);
                            return Ok(None);
                        }
                        self.skip_newlines()?;
                        if self.is("]") {
                            return err(bracket, "syntax error: empty subscript");
                        }
                        push(frames, frame(Pending::Index(id, vec![])))?;
                        return Ok(Some((0, Ctx::Full)));
                    }
                };
                self.advance()?;
                self.skip_newlines()?;
                if self.eat(")")? {
                    *out = self.call(callee, vec![], line)?;
                    return Ok(None);
                }
                push(frames, frame(Pending::Call(callee, vec![])))?;
                return Ok(Some((0, Ctx::Full)));
            }
            Tok::P(p) => *p,
            Tok::Eof => {
                return err(line, "syntax error: unexpected end of input in expression");
            }
            Tok::Newline => "",
        };
        if op == "/" || op == "/=" {
            *out = self.regex_literal()?;
            return Ok(None);
        }
        let (what, next) = match op {
            "(" => {
                self.advance()?;
                self.skip_newlines()?;
                if self.is(")") {
                    return err(line, "syntax error: empty parentheses '()'");
                }
                push(frames, frame(Pending::Paren(vec![])))?;
                return Ok(Some((0, Ctx::Full)));
            }
            "getline" => {
                if self.posix && ctx == Ctx::Print {
                    return err(
                        line,
                        "syntax error: getline requires parentheses in print under --posix",
                    );
                }
                self.advance()?;
                return self.getline(frames, line, None, (bp, ctx), out);
            }
            "$" => (Pending::Field, PRIMARY_R),
            "!" => (Pending::Unary(UnOp::Not), UNARY_R),
            "+" => (Pending::Unary(UnOp::Plus), UNARY_R),
            "-" => (Pending::Unary(UnOp::Neg), UNARY_R),
            "++" => (Pending::PreIncr(Incr::PreInc), PRIMARY_R),
            "--" => (Pending::PreIncr(Incr::PreDec), PRIMARY_R),
            _ => return err(line, "syntax error: expected expression"),
        };
        self.advance()?;
        push(frames, frame(what))?;
        Ok(Some((next, ctx)))
    }

    /// Consumes a binary or postfix operator that binds at least as tightly as `bp`.
    /// `Ok(Err(()))` means the operand is complete.
    fn infix(
        &mut self,
        frames: &mut Vec<Frame>,
        bp: u8,
        ctx: Ctx,
        cur: &mut ExprId,
    ) -> Res<Result<Next, ()>> {
        let line = self.cur.line;
        let op = match self.cur.tok {
            Tok::P(p) => p,
            Tok::Number(_) | Tok::Str(_) | Tok::Ident(_) | Tok::FuncIdent(_) => "operand",
            _ => "",
        };
        if (op == "++" || op == "--") && POST_L >= bp && self.is_lvalue(*cur) {
            let k = if op == "++" {
                Incr::PostInc
            } else {
                Incr::PostDec
            };
            self.advance()?;
            *cur = self.ast.push_expr(Expr::Incr(k, *cur), line, 0);
            return Ok(Ok(None));
        }
        let arith = |op| match op {
            "^" => Some((ArithOp::Pow, POW_L, POW_R)),
            "*" => Some((ArithOp::Mul, MUL_L, MUL_L + 1)),
            "/" => Some((ArithOp::Div, MUL_L, MUL_L + 1)),
            "%" => Some((ArithOp::Mod, MUL_L, MUL_L + 1)),
            "+" => Some((ArithOp::Add, ADD_L, ADD_L + 1)),
            "-" => Some((ArithOp::Sub, ADD_L, ADD_L + 1)),
            _ => None,
        };
        let concat = matches!(op, "operand" | "$" | "(" | "!" | "++" | "--" | "getline");
        // `(operator, left power, right power, assignment allowed on the right, newline allowed)`
        let binary = match op {
            _ if arith(op).is_some_and(|a| a.1 >= bp) => {
                arith(op).map(|a| (BinOp::Arith(a.0), a.2, false, false))
            }
            _ if concat && CAT_L >= bp => Some((BinOp::Concat, CAT_L + 1, false, false)),
            "~" if MATCH_L >= bp => Some((BinOp::Match, MATCH_L + 1, true, false)),
            "!~" if MATCH_L >= bp => Some((BinOp::NotMatch, MATCH_L + 1, true, false)),
            "&&" if AND_L >= bp => Some((BinOp::And, AND_L + 1, true, true)),
            "||" if OR_L >= bp => Some((BinOp::Or, OR_L + 1, true, true)),
            _ => None,
        };
        if let Some((bin, next, assign, newline)) = binary {
            if bin != BinOp::Concat {
                self.advance()?;
            }
            if newline {
                self.skip_newlines()?;
            }
            let lhs = self.value(*cur);
            let what = Pending::Binary(bin, lhs, assign);
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Ok(Some((next, ctx))));
        }
        if op == "|" && ctx == Ctx::Full && PIPE_L >= bp {
            let mut ahead = self.lx;
            if ahead.next()?.tok == Tok::P("getline") {
                if self.safe {
                    return self.unsafe_op(line, "cmd | getline");
                }
                let cmd = self.value(*cur);
                self.advance()?;
                self.advance()?;
                return Ok(Ok(self.getline(frames, line, Some(cmd), (bp, ctx), cur)?));
            }
        }
        let rel = match op {
            _ if ctx == Ctx::Print && (self.posix || op == ">") => None,
            "==" => Some(RelOp::Eq),
            "!=" => Some(RelOp::Ne),
            "<" => Some(RelOp::Lt),
            "<=" => Some(RelOp::Le),
            ">" => Some(RelOp::Gt),
            ">=" => Some(RelOp::Ge),
            _ => None,
        };
        if let Some(rel) = rel
            && REL_L >= bp
        {
            let lhs = self.value(*cur);
            if self.ast.prec[lhs.0 as usize] == PREC_REL {
                return err(line, "syntax error: relational operators cannot be chained");
            }
            self.advance()?;
            let what = Pending::Rel(rel, lhs);
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Ok(Some((REL_L + 1, ctx))));
        }
        if op == "in" && IN_L >= bp {
            self.advance()?;
            let arr = self.array_ident("syntax error: expected array name after 'in'")?;
            let lhs = self.value(*cur);
            *cur = self.ast.push_expr(Expr::In(vec![lhs], arr), line, 0);
            return Ok(Ok(None));
        }
        if op == "?" && COND_L >= bp {
            self.advance()?;
            if !self.posix {
                self.skip_newlines()?;
            }
            let what = Pending::Then(self.value(*cur));
            push(
                frames,
                Frame {
                    what,
                    line,
                    bp,
                    ctx,
                },
            )?;
            return Ok(Ok(Some((0, ctx))));
        }
        let assign = match op {
            "=" => Some(None),
            "+=" => Some(Some(ArithOp::Add)),
            "-=" => Some(Some(ArithOp::Sub)),
            "*=" => Some(Some(ArithOp::Mul)),
            "/=" => Some(Some(ArithOp::Div)),
            "%=" => Some(Some(ArithOp::Mod)),
            "^=" => Some(Some(ArithOp::Pow)),
            _ => None,
        };
        if let Some(assign) = assign {
            let after_operator = matches!(
                frames.last().map(|f| &f.what),
                Some(Pending::Binary(_, _, true) | Pending::Rel(..) | Pending::Else(..))
            );
            if ASSIGN_L >= bp && !self.is_lvalue(*cur) {
                return err(line, "syntax error: invalid assignment target");
            }
            if ASSIGN_L >= bp || (after_operator && self.is_lvalue(*cur)) {
                self.advance()?;
                let what = Pending::Assign(assign, *cur);
                push(
                    frames,
                    Frame {
                        what,
                        line,
                        bp,
                        ctx,
                    },
                )?;
                return Ok(Ok(Some((ASSIGN_R, ctx))));
            }
        }
        Ok(Err(()))
    }

    fn expr_from(&mut self, seed: Option<ExprId>, ctx: Ctx) -> Res<ExprId> {
        let mut frames: Vec<Frame> = vec![];
        let (mut bp, mut ctx) = (0, ctx);
        let mut need_operand = seed.is_none();
        let mut cur = seed.unwrap_or(ExprId(0));
        loop {
            let next = if need_operand {
                self.prefix(&mut frames, bp, ctx, &mut cur)?
            } else {
                match self.infix(&mut frames, bp, ctx, &mut cur)? {
                    Ok(next) => next,
                    Err(()) => {
                        let Some(f) = frames.pop() else {
                            return Ok(self.value(cur));
                        };
                        (bp, ctx) = (f.bp, f.ctx);
                        self.reduce(&mut frames, f, &mut cur)?
                    }
                }
            };
            need_operand = next.is_some();
            if let Some(n) = next {
                (bp, ctx) = n;
            }
        }
    }

    /// After a comma, parses the next list item; otherwise closes the list.
    fn list_continues(&mut self) -> Res<bool> {
        self.skip_newlines()?;
        let more = self.eat(",")?;
        if more {
            self.skip_newlines()?;
        }
        Ok(more)
    }

    /// Completes the operation in `f` with the finished operand `cur`.
    fn reduce(&mut self, frames: &mut Vec<Frame>, f: Frame, cur: &mut ExprId) -> Res<Next> {
        let Frame {
            what,
            line,
            bp,
            ctx,
        } = f;
        let again = Ok(Some((0, Ctx::Full)));
        let e = match what {
            Pending::Unary(op) => Expr::Unary(op, self.value(*cur)),
            Pending::PreIncr(k) => {
                if !self.is_lvalue(*cur) {
                    return err(line, "syntax error: invalid increment/decrement operand");
                }
                Expr::Incr(k, *cur)
            }
            Pending::Field => Expr::Field(self.value(*cur)),
            Pending::Binary(op, lhs, _) => {
                let rhs = if matches!(op, BinOp::Match | BinOp::NotMatch) {
                    *cur
                } else {
                    self.value(*cur)
                };
                Expr::Binary(op, lhs, rhs)
            }
            Pending::Rel(op, lhs) => {
                let rhs = self.value(*cur);
                *cur = self.ast.push_expr(Expr::Rel(op, lhs, rhs), line, PREC_REL);
                return Ok(None);
            }
            Pending::Assign(op, target) => Expr::Assign(op, target, self.value(*cur)),
            Pending::Then(cond) => {
                self.expect(":")?;
                if !self.posix {
                    self.skip_newlines()?;
                }
                let what = Pending::Else(cond, self.value(*cur));
                frames.push(Frame {
                    what,
                    line,
                    bp,
                    ctx,
                });
                return Ok(Some((COND_R, ctx)));
            }
            Pending::Else(cond, then) => Expr::Ternary(cond, then, self.value(*cur)),
            Pending::Paren(mut items) => {
                items.push(self.value(*cur));
                if self.list_continues()? {
                    let what = Pending::Paren(items);
                    frames.push(Frame {
                        what,
                        line,
                        bp,
                        ctx,
                    });
                    return again;
                }
                self.expect(")")?;
                if items.len() == 1 {
                    Expr::Group(items[0])
                } else {
                    self.expect("in")?;
                    let arr = self.array_ident("syntax error: expected array name after 'in'")?;
                    Expr::In(items, arr)
                }
            }
            Pending::Index(name, mut keys) => {
                keys.push(self.value(*cur));
                if self.list_continues()? {
                    let what = Pending::Index(name, keys);
                    frames.push(Frame {
                        what,
                        line,
                        bp,
                        ctx,
                    });
                    return again;
                }
                self.expect("]")?;
                Expr::Index(name, keys)
            }
            Pending::Call(callee, mut args) => {
                args.push(self.call_arg(&callee, args.len(), *cur)?);
                if self.list_continues()? {
                    let what = Pending::Call(callee, args);
                    frames.push(Frame {
                        what,
                        line,
                        bp,
                        ctx,
                    });
                    return again;
                }
                self.expect(")")?;
                *cur = self.call(callee, args, line)?;
                return Ok(None);
            }
            Pending::GetlineField(cmd) => {
                let inner = self.value(*cur);
                let target = self.ast.push_expr(Expr::Field(inner), line, 0);
                return self.getline_source(frames, line, Some(target), cmd, (bp, ctx), cur);
            }
            Pending::GetlineIndex(name, cmd, mut keys) => {
                keys.push(self.value(*cur));
                if self.list_continues()? {
                    let what = Pending::GetlineIndex(name, cmd, keys);
                    frames.push(Frame {
                        what,
                        line,
                        bp,
                        ctx,
                    });
                    return again;
                }
                self.expect("]")?;
                let target = self.ast.push_expr(Expr::Index(name, keys), line, 0);
                return self.getline_source(frames, line, Some(target), cmd, (bp, ctx), cur);
            }
            Pending::GetlineSource(target) => Expr::Getline {
                target,
                source: Some(self.value(*cur)),
                pipe: false,
            },
        };
        *cur = self.ast.push_expr(e, line, 0);
        Ok(None)
    }
}

fn push(frames: &mut Vec<Frame>, f: Frame) -> Res<()> {
    if frames.len() >= MAX_DEPTH {
        return err(f.line, "expression nesting exceeds limit");
    }
    frames.push(f);
    Ok(())
}
