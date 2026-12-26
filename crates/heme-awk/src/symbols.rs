//! Name resolution: which names are arrays, which are scalars, and where they live.
//!
//! The syntax tree is walked in evaluation order, so the first conflicting use is the one
//! reported. Kinds then spread through calls that pass bare names until nothing changes.

use hashbrown::HashMap;

use crate::ast::*;

#[derive(Debug)]
pub struct CompileError {
    pub line: u32,
    pub msg: String,
}

type Res<T> = Result<T, CompileError>;

fn err<T>(line: u32, msg: impl Into<String>) -> Res<T> {
    Err(CompileError {
        line,
        msg: msg.into(),
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Unknown,
    Scalar,
    Array,
    /// Spreading stopped before a scalar and an array use met. The use that comes first
    /// decides while the program runs.
    Open,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Var {
    Local(u32),
    Global(u32),
    Special(Special),
    Argv,
    Environ,
}

/// Index of the code outside functions.
const MAIN: usize = usize::MAX;
/// How often kinds are spread through all calls.
const MAX_ROUNDS: usize = 64;

struct CallEdge {
    caller: usize,
    callee: usize,
    /// Bare names among the arguments; other arguments are scalars.
    args: Vec<Option<Var>>,
    line: u32,
}

pub struct Symbols {
    pub globals: Vec<Name>,
    global_ids: HashMap<Name, u32>,
    pub global_kinds: Vec<Kind>,
    pub funcs: HashMap<Name, usize>,
    locals: Vec<HashMap<Name, u32>>,
    pub local_kinds: Vec<Vec<Kind>>,
    edges: Vec<CallEdge>,
}

struct Walker<'a> {
    ast: &'a Ast,
    s: Symbols,
    func: usize,
}

impl Symbols {
    pub fn new(ast: &Ast) -> Res<Symbols> {
        let mut w = Walker {
            ast,
            s: Symbols {
                globals: vec![],
                global_ids: HashMap::new(),
                global_kinds: vec![],
                funcs: HashMap::new(),
                locals: vec![],
                local_kinds: vec![],
                edges: vec![],
            },
            func: MAIN,
        };
        for (i, f) in ast.funcs.iter().enumerate() {
            w.s.funcs.insert(f.name, i);
            w.s.locals
                .push((0..).zip(&f.params).map(|(i, p)| (*p, i)).collect());
            w.s.local_kinds.push(vec![Kind::Unknown; f.params.len()]);
        }
        for s in &ast.begins {
            w.stmt(*s)?;
        }
        for r in &ast.rules {
            match r.pat {
                Pattern::Always => {}
                Pattern::Single(e) => w.expr(e)?,
                Pattern::Range(a, b) => {
                    w.expr(a)?;
                    w.expr(b)?;
                }
            }
            if let Some(s) = r.action {
                w.stmt(s)?;
            }
        }
        for s in &ast.ends {
            w.stmt(*s)?;
        }
        for (i, f) in ast.funcs.iter().enumerate() {
            w.func = i;
            w.stmt(f.body)?;
        }
        w.s.spread()?;
        Ok(w.s)
    }

    /// Resolves a name in function `func`, or outside functions for `None`.
    pub fn lookup(&self, ast: &Ast, func: Option<usize>, name: Name) -> Option<Var> {
        match ast.name(name) {
            "ARGV" => return Some(Var::Argv),
            "ENVIRON" => return Some(Var::Environ),
            s => {
                if let Some(sv) = Special::from_name(s) {
                    return Some(Var::Special(sv));
                }
            }
        }
        func.and_then(|f| self.locals[f].get(&name))
            .map(|i| Var::Local(*i))
            .or_else(|| self.global_ids.get(&name).map(|i| Var::Global(*i)))
    }

    fn kind_mut(&mut self, func: usize, v: Var) -> Option<&mut Kind> {
        match v {
            Var::Local(i) => Some(&mut self.local_kinds[func][i as usize]),
            Var::Global(i) => Some(&mut self.global_kinds[i as usize]),
            _ => None,
        }
    }

    pub fn kind(&self, func: Option<usize>, v: Var) -> Kind {
        match v {
            Var::Local(i) => self.local_kinds[func.unwrap_or(MAIN)][i as usize],
            Var::Global(i) => self.global_kinds[i as usize],
            Var::Special(_) => Kind::Scalar,
            Var::Argv | Var::Environ => Kind::Array,
        }
    }

    fn spread(&mut self) -> Res<()> {
        let mut edges = std::mem::take(&mut self.edges);
        // Callers are visited in program order: the main program, then each function.
        edges.sort_by_key(|e| e.caller.wrapping_add(1));
        for _ in 0..MAX_ROUNDS {
            let mut changed = false;
            for e in &edges {
                for (p, arg) in e
                    .args
                    .iter()
                    .enumerate()
                    .take(self.local_kinds[e.callee].len())
                {
                    let formal = self.local_kinds[e.callee][p];
                    let actual = match arg {
                        None => Kind::Scalar,
                        Some(v) => match self.kind_mut(e.caller, *v) {
                            Some(k) => *k,
                            None => Kind::Array,
                        },
                    };
                    let merged = match (formal, actual) {
                        (k, Kind::Unknown) | (Kind::Unknown, k) => k,
                        (a, b) if a == b => a,
                        _ => {
                            return err(
                                e.line,
                                "variable or parameter used as both scalar and array across call",
                            );
                        }
                    };
                    changed |= merged != formal;
                    self.local_kinds[e.callee][p] = merged;
                    if let Some(k) = arg.and_then(|v| self.kind_mut(e.caller, v)) {
                        changed |= *k != merged;
                        *k = merged;
                    }
                }
            }
            if !changed {
                return Ok(());
            }
        }
        self.settle(&edges);
        Ok(())
    }

    /// Decides the kinds of names connected through calls when that took too many rounds:
    /// the one kind among them, or `Open`.
    fn settle(&mut self, edges: &[CallEdge]) {
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        }
        // Globals come first, then the parameters of each function.
        let mut first = vec![];
        let mut n = self.global_kinds.len();
        for k in &self.local_kinds {
            first.push(n);
            n += k.len();
        }
        let mut parent: Vec<usize> = (0..n).collect();
        for e in edges {
            for (p, arg) in e.args.iter().enumerate() {
                let actual = match arg {
                    Some(Var::Local(i)) => first[e.caller] + *i as usize,
                    Some(Var::Global(i)) => *i as usize,
                    _ => continue,
                };
                if p < self.local_kinds[e.callee].len() {
                    let (a, b) = (
                        find(&mut parent, first[e.callee] + p),
                        find(&mut parent, actual),
                    );
                    parent[a] = b;
                }
            }
        }
        let mut merged = vec![Kind::Unknown; n];
        let all = self
            .global_kinds
            .iter()
            .chain(self.local_kinds.iter().flatten());
        for (i, k) in all.enumerate() {
            let m = &mut merged[find(&mut parent, i)];
            *m = match (*m, *k) {
                (a, Kind::Unknown) => a,
                (Kind::Unknown, b) => b,
                (a, b) if a == b => a,
                _ => Kind::Open,
            };
        }
        let all = self.global_kinds.iter_mut();
        for (i, k) in all.chain(self.local_kinds.iter_mut().flatten()).enumerate() {
            *k = merged[find(&mut parent, i)];
        }
    }
}

impl Walker<'_> {
    fn resolve(&mut self, name: Name, line: u32) -> Res<Var> {
        let func = (self.func != MAIN).then_some(self.func);
        if let Some(v) = self.s.lookup(self.ast, func, name) {
            return Ok(v);
        }
        if self.s.funcs.contains_key(&name) {
            return err(line, "cannot use function name as variable");
        }
        let id = self.s.globals.len() as u32;
        self.s.globals.push(name);
        self.s.global_kinds.push(Kind::Unknown);
        self.s.global_ids.insert(name, id);
        Ok(Var::Global(id))
    }

    fn array(&mut self, name: Name, line: u32) -> Res<()> {
        let v = self.resolve(name, line)?;
        if matches!(v, Var::Special(_)) {
            return err(line, "cannot index special scalar variable as array");
        }
        if let Some(k) = self.s.kind_mut(self.func, v) {
            if *k == Kind::Scalar {
                return err(
                    line,
                    if matches!(v, Var::Local(_)) {
                        "parameter used as both scalar and array"
                    } else {
                        "global variable used as both scalar and array"
                    },
                );
            }
            *k = Kind::Array;
        }
        Ok(())
    }

    fn scalar(&mut self, name: Name, line: u32, if_array: &str, if_builtin: &str) -> Res<()> {
        let v = self.resolve(name, line)?;
        if matches!(v, Var::Argv | Var::Environ) {
            return err(line, if_builtin);
        }
        if let Some(k) = self.s.kind_mut(self.func, v) {
            if *k == Kind::Array {
                return err(line, if_array);
            }
            *k = Kind::Scalar;
        }
        Ok(())
    }

    fn exprs(&mut self, v: &[ExprId]) -> Res<()> {
        v.iter().try_for_each(|e| self.expr(*e))
    }

    fn lvalue(&mut self, id: ExprId) -> Res<()> {
        let id = self.ast.ungroup(id);
        match self.ast.expr(id) {
            Expr::Var(n) => self.scalar(
                *n,
                self.ast.info(id).line,
                "cannot assign to array as scalar",
                "cannot assign to built-in array",
            ),
            _ => self.expr(id),
        }
    }

    fn expr(&mut self, id: ExprId) -> Res<()> {
        let ast = self.ast;
        let id = ast.ungroup(id);
        let line = ast.info(id).line;
        match ast.expr(id) {
            Expr::Num(_) | Expr::Str(_) | Expr::Regex(_) => Ok(()),
            Expr::Var(n) => self.scalar(
                *n,
                line,
                "cannot use array in scalar context",
                "cannot use built-in array in scalar context",
            ),
            Expr::Group(e) | Expr::Field(e) | Expr::Unary(_, e) => self.expr(*e),
            Expr::Index(n, keys) | Expr::In(keys, n) => {
                self.exprs(keys)?;
                self.array(*n, line)
            }
            Expr::Binary(_, a, b) | Expr::Rel(_, a, b) => {
                self.expr(*a)?;
                self.expr(*b)
            }
            Expr::Ternary(a, b, c) => self.exprs(&[*a, *b, *c]),
            Expr::Assign(_, t, r) => {
                self.lvalue(*t)?;
                self.expr(*r)
            }
            Expr::Incr(_, t) => self.lvalue(*t),
            Expr::Builtin(f, args) => match f {
                Func::Sub | Func::Gsub => {
                    self.exprs(&args[..2])?;
                    args.get(2).map_or(Ok(()), |t| self.lvalue(*t))
                }
                Func::Length if args.len() == 1 => {
                    // `length(x)` alone does not decide what `x` is.
                    match ast.expr(ast.ungroup(args[0])) {
                        Expr::Var(n) => self.resolve(*n, line).map(drop),
                        _ => self.expr(args[0]),
                    }
                }
                Func::Split => {
                    if let Expr::Var(n) = ast.expr(ast.ungroup(args[1])) {
                        self.array(*n, line)?;
                    }
                    self.expr(args[0])?;
                    self.exprs(&args[2..])
                }
                _ => self.exprs(args),
            },
            Expr::Call(n, args) => {
                let Some(callee) = self.s.funcs.get(n).copied() else {
                    return err(line, format!("calling undefined function {}", ast.name(*n)));
                };
                let mut bare = vec![];
                for a in args {
                    let v = match ast.expr(ast.ungroup(*a)) {
                        Expr::Var(n) => Some(self.resolve(*n, line)?),
                        _ => None,
                    };
                    let v = v.filter(|v| !matches!(v, Var::Special(_)));
                    if v.is_none() {
                        self.expr(*a)?;
                    }
                    bare.push(v);
                }
                self.s.edges.push(CallEdge {
                    caller: self.func,
                    callee,
                    args: bare,
                    line,
                });
                Ok(())
            }
            Expr::Getline { target, source, .. } => {
                if let Some(t) = target {
                    self.lvalue(*t)?;
                }
                source.map_or(Ok(()), |s| self.expr(s))
            }
        }
    }

    fn stmt(&mut self, id: StmtId) -> Res<()> {
        let ast = self.ast;
        let line = ast.stmt_line(id);
        match ast.stmt(id) {
            Stmt::Expr(e) | Stmt::Exit(Some(e)) | Stmt::Return(Some(e)) => self.expr(*e),
            Stmt::Block(v) => v.iter().try_for_each(|s| self.stmt(*s)),
            Stmt::Print { args, target, .. } => {
                self.exprs(args)?;
                target.map_or(Ok(()), |t| self.expr(t))
            }
            Stmt::If(c, a, b) => {
                self.expr(*c)?;
                self.stmt(*a)?;
                b.map_or(Ok(()), |b| self.stmt(b))
            }
            Stmt::While(c, b) => {
                self.expr(*c)?;
                self.stmt(*b)
            }
            Stmt::DoWhile(b, c) => {
                self.stmt(*b)?;
                self.expr(*c)
            }
            Stmt::For(init, cond, post, body) => {
                init.map_or(Ok(()), |s| self.stmt(s))?;
                cond.map_or(Ok(()), |e| self.expr(e))?;
                self.stmt(*body)?;
                post.map_or(Ok(()), |s| self.stmt(s))
            }
            Stmt::ForIn(var, arr, body) => {
                const MSG: &str = "for-in loop variable cannot be an array";
                self.array(*arr, line)?;
                self.scalar(*var, line, MSG, MSG)?;
                self.stmt(*body)
            }
            Stmt::Delete(arr, keys) => {
                self.exprs(keys)?;
                self.array(*arr, line)
            }
            Stmt::DeleteAll(arr) => self.array(*arr, line),
            Stmt::Empty
            | Stmt::Break
            | Stmt::Continue
            | Stmt::Next
            | Stmt::Nextfile
            | Stmt::Exit(None)
            | Stmt::Return(None) => Ok(()),
        }
    }
}
