//! Arena syntax tree.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ExprId(pub u32);
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StmtId(pub u32);
/// Interned identifier.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RelOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl RelOp {
    /// The operator for exchanged operands.
    pub fn flip(self) -> RelOp {
        match self {
            RelOp::Lt => RelOp::Gt,
            RelOp::Le => RelOp::Ge,
            RelOp::Gt => RelOp::Lt,
            RelOp::Ge => RelOp::Le,
            op => op,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BinOp {
    Arith(ArithOp),
    Concat,
    And,
    Or,
    Match,
    NotMatch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UnOp {
    Plus,
    Neg,
    Not,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Incr {
    PreInc,
    PreDec,
    PostInc,
    PostDec,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Redir {
    None,
    Trunc,
    Append,
    Pipe,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Func {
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

impl Func {
    pub fn from_name(name: &str) -> Option<Func> {
        use Func::*;
        Some(match name {
            "atan2" => Atan2,
            "cos" => Cos,
            "sin" => Sin,
            "exp" => Exp,
            "log" => Log,
            "sqrt" => Sqrt,
            "int" => Int,
            "rand" => Rand,
            "srand" => Srand,
            "index" => Index,
            "length" => Length,
            "match" => Match,
            "split" => Split,
            "sprintf" => Sprintf,
            "sub" => Sub,
            "gsub" => Gsub,
            "substr" => Substr,
            "tolower" => Tolower,
            "toupper" => Toupper,
            "system" => System,
            "close" => Close,
            "fflush" => Fflush,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Special {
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

impl Special {
    pub fn from_name(name: &str) -> Option<Special> {
        use Special::*;
        Some(match name {
            "NF" => Nf,
            "NR" => Nr,
            "FNR" => Fnr,
            "FS" => Fs,
            "RS" => Rs,
            "OFS" => Ofs,
            "ORS" => Ors,
            "OFMT" => Ofmt,
            "CONVFMT" => Convfmt,
            "SUBSEP" => Subsep,
            "RSTART" => Rstart,
            "RLENGTH" => Rlength,
            "FILENAME" => Filename,
            "ARGC" => Argc,
            _ => return None,
        })
    }
}

/// Whether `name` cannot be a function or parameter name.
pub fn is_reserved(name: &str) -> bool {
    Special::from_name(name).is_some() || name == "ARGV" || name == "ENVIRON"
}

#[derive(Debug)]
pub enum Expr {
    Num(f64),
    Str(Vec<u8>),
    /// Index into `Ast::regexes`.
    Regex(u32),
    Var(Name),
    Group(ExprId),
    Field(ExprId),
    Index(Name, Vec<ExprId>),
    Unary(UnOp, ExprId),
    Binary(BinOp, ExprId, ExprId),
    Rel(RelOp, ExprId, ExprId),
    In(Vec<ExprId>, Name),
    Ternary(ExprId, ExprId, ExprId),
    /// `None` is plain assignment.
    Assign(Option<ArithOp>, ExprId, ExprId),
    Incr(Incr, ExprId),
    Builtin(Func, Vec<ExprId>),
    Call(Name, Vec<ExprId>),
    Getline {
        target: Option<ExprId>,
        source: Option<ExprId>,
        pipe: bool,
    },
}

#[derive(Debug)]
pub enum Stmt {
    Empty,
    Expr(ExprId),
    Block(Vec<StmtId>),
    Print {
        printf: bool,
        args: Vec<ExprId>,
        redir: Redir,
        target: Option<ExprId>,
    },
    If(ExprId, StmtId, Option<StmtId>),
    While(ExprId, StmtId),
    DoWhile(StmtId, ExprId),
    For(Option<StmtId>, Option<ExprId>, Option<StmtId>, StmtId),
    ForIn(Name, Name, StmtId),
    Delete(Name, Vec<ExprId>),
    DeleteAll(Name),
    Break,
    Continue,
    Next,
    Nextfile,
    Exit(Option<ExprId>),
    Return(Option<ExprId>),
}

#[derive(Clone, Copy, Debug)]
pub enum Pattern {
    Always,
    Single(ExprId),
    Range(ExprId, ExprId),
}

#[derive(Debug)]
pub struct Rule {
    pub pat: Pattern,
    /// `None` prints the record.
    pub action: Option<StmtId>,
}

#[derive(Debug)]
pub struct FnDef {
    pub name: Name,
    pub params: Vec<Name>,
    pub body: StmtId,
}

/// Facts about a subtree, computed as nodes are added.
#[derive(Clone, Copy, Default)]
pub struct Info {
    pub line: u32,
    /// Height of the subtree; deep trees are compiled on a bigger stack.
    depth: u32,
    /// Evaluation can change a variable or the record.
    pub impure: bool,
    /// Evaluation reads or creates array elements.
    pub arrays: bool,
}

pub struct RegexLit {
    pub text: Vec<u8>,
    pub line: u32,
    /// Estimated size when compiled.
    pub bytes: usize,
}

#[derive(Default)]
pub struct Ast {
    pub names: Vec<String>,
    name_ids: hashbrown::HashMap<String, Name>,
    pub exprs: Vec<Expr>,
    pub info: Vec<Info>,
    /// Pratt-parser precedence of each expression; groups reset it.
    pub prec: Vec<u8>,
    pub stmts: Vec<Stmt>,
    stmt_info: Vec<Info>,
    pub regexes: Vec<RegexLit>,
    pub begins: Vec<StmtId>,
    pub rules: Vec<Rule>,
    pub ends: Vec<StmtId>,
    pub funcs: Vec<FnDef>,
    pub max_depth: u32,
}

impl Ast {
    pub fn intern(&mut self, s: &str) -> Name {
        if let Some(n) = self.name_ids.get(s) {
            return *n;
        }
        let n = Name(self.names.len() as u32);
        self.names.push(s.to_string());
        self.name_ids.insert(s.to_string(), n);
        n
    }

    pub fn name(&self, n: Name) -> &str {
        &self.names[n.0 as usize]
    }

    pub fn expr(&self, id: ExprId) -> &Expr {
        &self.exprs[id.0 as usize]
    }

    pub fn stmt(&self, id: StmtId) -> &Stmt {
        &self.stmts[id.0 as usize]
    }

    pub fn info(&self, id: ExprId) -> Info {
        self.info[id.0 as usize]
    }

    pub fn stmt_line(&self, id: StmtId) -> u32 {
        self.stmt_info[id.0 as usize].line
    }

    /// Skips parentheses.
    pub fn ungroup(&self, mut id: ExprId) -> ExprId {
        while let Expr::Group(e) = self.expr(id) {
            id = *e;
        }
        id
    }

    fn join(&mut self, line: u32, exprs: &[ExprId], stmts: &[StmtId]) -> Info {
        let mut r = Info {
            line,
            ..Info::default()
        };
        let children = exprs
            .iter()
            .map(|e| self.info[e.0 as usize])
            .chain(stmts.iter().map(|s| self.stmt_info[s.0 as usize]));
        for i in children {
            r.depth = r.depth.max(i.depth);
            r.impure |= i.impure;
            r.arrays |= i.arrays;
        }
        r.depth += 1;
        self.max_depth = self.max_depth.max(r.depth);
        r
    }

    pub fn push_expr(&mut self, e: Expr, line: u32, prec: u8) -> ExprId {
        let two;
        let three;
        let kids: &[ExprId] = match &e {
            Expr::Num(_) | Expr::Str(_) | Expr::Regex(_) | Expr::Var(_) => &[],
            Expr::Group(a) | Expr::Field(a) | Expr::Unary(_, a) | Expr::Incr(_, a) => {
                std::slice::from_ref(a)
            }
            Expr::Binary(_, a, b) | Expr::Rel(_, a, b) | Expr::Assign(_, a, b) => {
                two = [*a, *b];
                &two
            }
            Expr::Ternary(a, b, c) => {
                three = [*a, *b, *c];
                &three
            }
            Expr::Index(_, v) | Expr::In(v, _) | Expr::Builtin(_, v) | Expr::Call(_, v) => v,
            Expr::Getline { target, source, .. } => {
                three =
                    [target.or(*source), source.or(*target), None].map(|e| e.unwrap_or(ExprId(0)));
                &three[..if target.or(*source).is_some() { 2 } else { 0 }]
            }
        };
        let kids = kids.to_vec();
        let mut info = self.join(line, &kids, &[]);
        info.impure |= matches!(
            e,
            Expr::Assign(..)
                | Expr::Incr(..)
                | Expr::Getline { .. }
                | Expr::Call(..)
                | Expr::Builtin(Func::Sub | Func::Gsub, _)
        );
        info.arrays |= info.impure
            || matches!(
                e,
                Expr::Index(..) | Expr::In(..) | Expr::Builtin(Func::Split | Func::Length, _)
            );
        let id = ExprId(self.exprs.len() as u32);
        self.exprs.push(e);
        self.info.push(info);
        self.prec.push(prec);
        id
    }

    pub fn push_stmt(&mut self, s: Stmt, line: u32) -> StmtId {
        let mut es = vec![];
        let mut ss = vec![];
        match &s {
            Stmt::Expr(e) => es.push(*e),
            Stmt::Block(v) => ss.extend_from_slice(v),
            Stmt::Print { args, target, .. } => {
                es.extend_from_slice(args);
                es.extend(*target);
            }
            Stmt::If(c, a, b) => {
                es.push(*c);
                ss.push(*a);
                ss.extend(*b);
            }
            Stmt::While(c, b) | Stmt::DoWhile(b, c) => {
                es.push(*c);
                ss.push(*b);
            }
            Stmt::For(i, c, p, b) => {
                es.extend(*c);
                ss.extend(i.iter().chain(p));
                ss.push(*b);
            }
            Stmt::ForIn(_, _, b) => ss.push(*b),
            Stmt::Delete(_, k) => es.extend_from_slice(k),
            Stmt::Exit(e) | Stmt::Return(e) => es.extend(*e),
            _ => {}
        }
        let info = self.join(line, &es, &ss);
        let id = StmtId(self.stmts.len() as u32);
        self.stmts.push(s);
        self.stmt_info.push(info);
        id
    }
}
