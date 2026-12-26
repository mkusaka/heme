//! Syntax tree to bytecode.
//!
//! Operands are read when an instruction runs, not when they are compiled. If a later
//! operand of the same instruction can change variables or the record, the earlier ones
//! are copied to temporaries first (`pin`), which keeps left-to-right evaluation.

use hashbrown::HashMap;

use crate::ast::*;
use crate::code::*;
use crate::symbols::{CompileError, Kind, Symbols, Var};

struct Loop {
    brk: u32,
    cont: u32,
    iters: usize,
}

#[derive(Clone, Copy)]
struct Mark(u32, u32);

struct Compiler<'a> {
    ast: &'a Ast,
    sym: &'a Symbols,
    p: Program,
    func: Option<usize>,
    /// Instruction position of each label.
    labels: Vec<u32>,
    loops: Vec<Loop>,
    iters: usize,
    /// Next free register and high-water mark of each bank.
    v: u32,
    f: u32,
    max: Mark,
    params: u32,
    num_consts: HashMap<u64, Opd>,
    str_consts: HashMap<Vec<u8>, Opd>,
    uses_record: bool,
    too_big: bool,
}

pub fn compile(ast: &Ast) -> Result<Program, CompileError> {
    let sym = Symbols::new(ast)?;
    let mut c = Compiler {
        ast,
        sym: &sym,
        p: Program::default(),
        func: None,
        labels: vec![],
        loops: vec![],
        iters: 0,
        v: 0,
        f: 0,
        max: Mark(0, 0),
        params: 0,
        num_consts: HashMap::new(),
        str_consts: HashMap::new(),
        uses_record: false,
        too_big: false,
    };
    c.p.globals = sym
        .globals
        .iter()
        .zip(&sym.global_kinds)
        .map(|(n, k)| (ast.name(*n).to_string(), *k == Kind::Array))
        .collect();
    if !ast.begins.is_empty() {
        c.p.begin = Some(c.section(0, |c| ast.begins.iter().for_each(|s| c.stmt(*s))));
    }
    if !ast.rules.is_empty() {
        c.p.main = Some(c.section(0, |c| ast.rules.iter().for_each(|r| c.rule(r))));
        c.p.only_literal = c.only_literal();
    }
    c.uses_record = false;
    if !ast.ends.is_empty() {
        c.p.end = Some(c.section(0, |c| ast.ends.iter().for_each(|s| c.stmt(*s))));
    }
    for (i, f) in ast.funcs.iter().enumerate() {
        c.func = Some(i);
        let mut s = c.section(f.params.len() as u32, |c| {
            c.stmt(f.body);
            let none = c.none();
            c.emit(Op::Return { a: none });
        });
        s.has_arrays = sym.local_kinds[i].contains(&Kind::Array);
        c.p.funcs.push(s);
        c.p.func_names.push(ast.name(f.name).to_string());
    }
    c.p.end_uses_record = c.uses_record;
    c.p.regexes = ast.regexes.clone();
    if c.too_big || c.p.globals.len() >= INDEX_LIMIT || c.p.args.len() >= INDEX_LIMIT {
        return Err(CompileError {
            line: 0,
            msg: "program too large".into(),
        });
    }
    c.link();
    Ok(c.p)
}

impl Compiler<'_> {
    // ---- Emission helpers ----

    fn emit(&mut self, op: Op) {
        self.p.code.push(op);
    }

    fn section(&mut self, params: u32, body: impl FnOnce(&mut Self)) -> Section {
        let entry = self.p.code.len();
        self.params = params;
        (self.v, self.f, self.max) = (params, 0, Mark(params, 0));
        body(self);
        self.emit(Op::End);
        Section {
            entry,
            values: self.max.0 as usize,
            nums: self.max.1 as usize,
            params: params as usize,
            has_arrays: false,
        }
    }

    fn label(&mut self) -> u32 {
        self.labels.push(u32::MAX);
        self.labels.len() as u32 - 1
    }

    fn place(&mut self, label: u32) {
        self.labels[label as usize] = self.p.code.len() as u32;
    }

    /// Replaces labels by positions.
    fn link(&mut self) {
        for op in &mut self.p.code {
            if let Op::Jmp { t }
            | Op::JTrue { t, .. }
            | Op::JCmp { t, .. }
            | Op::IterNext { t, .. }
            | Op::JRange { t, .. } = op
            {
                *t = self.labels[*t as usize];
            }
        }
    }

    fn mark(&self) -> Mark {
        Mark(self.v, self.f)
    }

    /// Frees registers allocated since `m`. An instruction may write its result over its
    /// own operands because it reads them first.
    fn release(&mut self, m: Mark) {
        (self.v, self.f) = (m.0, m.1);
    }

    fn vreg(&mut self) -> u32 {
        self.v += 1;
        self.max.0 = self.max.0.max(self.v);
        self.too_big |= self.v as usize >= INDEX_LIMIT;
        self.v - 1
    }

    fn freg(&mut self) -> u32 {
        self.f += 1;
        self.max.1 = self.max.1.max(self.f);
        self.too_big |= self.f as usize >= INDEX_LIMIT;
        self.f - 1
    }

    fn constant(&mut self, c: Const) -> Opd {
        self.p.consts.push(c);
        self.too_big |= self.p.consts.len() >= INDEX_LIMIT;
        Opd::new(Tag::Const, self.p.consts.len() as u32 - 1)
    }

    fn num_const(&mut self, x: f64) -> Opd {
        if let Some(o) = self.num_consts.get(&x.to_bits()) {
            return *o;
        }
        let o = self.constant(Const::Num(x));
        self.num_consts.insert(x.to_bits(), o);
        o
    }

    fn str_const(&mut self, s: &[u8]) -> Opd {
        if let Some(o) = self.str_consts.get(s) {
            return *o;
        }
        let o = self.constant(Const::Str(s.to_vec()));
        self.str_consts.insert(s.to_vec(), o);
        o
    }

    /// An operand for instructions that ignore it, and the value of a bare `return`.
    fn none(&self) -> Opd {
        Opd::NONE
    }

    fn args(&mut self, v: &[Opd]) -> (u32, u32) {
        let at = self.p.args.len() as u32;
        self.p.args.extend_from_slice(v);
        (at, v.len() as u32)
    }

    fn is_temp(&self, o: Opd) -> bool {
        o.tag() == Tag::V && o.index() >= self.params as usize
    }

    fn is_num(&self, o: Opd) -> bool {
        match o.tag() {
            Tag::F => true,
            Tag::Const => matches!(self.p.consts[o.index()], Const::Num(_)),
            _ => false,
        }
    }

    /// Copies an operand that later evaluation could change.
    fn pin(&mut self, o: Opd) -> Opd {
        if matches!(o.tag(), Tag::F | Tag::Const | Tag::Regex) || self.is_temp(o) {
            return o;
        }
        let to = Opd::new(Tag::V, self.vreg());
        self.emit(Op::Set { to, a: o });
        to
    }

    // ---- Names ----

    fn var(&mut self, name: Name) -> Var {
        let v = self.sym.lookup(self.ast, self.func, name);
        let v = v.expect("every name was resolved");
        if v == Var::Environ {
            self.p.uses_environ = true;
        }
        v
    }

    fn var_opd(v: Var) -> Option<Opd> {
        match v {
            Var::Local(i) => Some(Opd::new(Tag::V, i)),
            Var::Global(i) => Some(Opd::new(Tag::Global, i)),
            _ => None,
        }
    }

    fn arr(&mut self, name: Name) -> Arr {
        match self.var(name) {
            Var::Local(i) => Arr::local(i),
            Var::Global(i) => Arr::shared(i),
            Var::Argv => self.p.argv(),
            Var::Environ => self.p.environ(),
            Var::Special(_) => unreachable!("rejected during name resolution"),
        }
    }

    // ---- Expressions ----

    /// Compiles a list so that all operands are valid together. `later` tells whether
    /// something impure is still evaluated before they are used.
    fn list(&mut self, ids: &[ExprId], later: bool) -> Vec<Opd> {
        let last = ids.iter().rposition(|e| self.ast.info(*e).impure);
        let mut out = vec![];
        for (i, e) in ids.iter().enumerate() {
            let o = self.expr(*e);
            out.push(if later || last.is_some_and(|l| i < l) {
                self.pin(o)
            } else {
                o
            });
        }
        out
    }

    /// A subscript list as one operand.
    fn key(&mut self, keys: &[ExprId], later: bool) -> Opd {
        if let [k] = keys {
            let o = self.expr(*k);
            return if later { self.pin(o) } else { o };
        }
        let m = self.mark();
        let parts = self.list(keys, false);
        self.release(m);
        let (at, n) = self.args(&parts);
        let d = self.vreg();
        self.emit(Op::Join { d, at, n });
        Opd::new(Tag::V, d)
    }

    /// Compiles an expression whose numeric value is all that matters.
    fn num(&mut self, id: ExprId) -> Opd {
        let id = self.ast.ungroup(id);
        match self.ast.expr(id) {
            Expr::Index(name, keys) => {
                let m = self.mark();
                let k = self.key(keys, false);
                let arr = self.arr(*name);
                self.release(m);
                let d = self.freg();
                self.emit(Op::GetNum { d, arr, k });
                Opd::new(Tag::F, d)
            }
            Expr::Var(name) => match self.var(*name) {
                Var::Special(sv) => {
                    self.uses_record |= sv == Special::Nf;
                    let d = self.freg();
                    self.emit(Op::SpecialNum { sv, d });
                    Opd::new(Tag::F, d)
                }
                _ => self.expr(id),
            },
            _ => self.expr(id),
        }
    }

    fn pair(&mut self, a: ExprId, b: ExprId, num: bool) -> (Opd, Opd) {
        let one = |c: &mut Self, e| if num { c.num(e) } else { c.expr(e) };
        let mut x = one(self, a);
        if self.ast.info(b).impure {
            x = self.pin(x);
        }
        (x, one(self, b))
    }

    fn field_no(&mut self, e: ExprId) -> Opd {
        self.uses_record = true;
        if let Expr::Num(x) = self.ast.expr(self.ast.ungroup(e))
            && x.trunc() == *x
            && (0.0..=crate::record::MAX_FIELD as f64).contains(x)
        {
            self.p.last_field = self.p.last_field.max(*x as usize);
            return Opd::new(Tag::Field, *x as u32);
        }
        self.p.last_field = usize::MAX;
        let m = self.mark();
        let a = self.num(e);
        self.release(m);
        let d = self.freg();
        self.emit(Op::FieldNo { d, a });
        Opd::new(Tag::FieldAt, d)
    }

    fn pat(&mut self, e: ExprId) -> Opd {
        match self.ast.expr(self.ast.ungroup(e)) {
            Expr::Regex(i) => Opd::new(Tag::Regex, *i),
            _ => self.expr(e),
        }
    }

    /// Flattens a chain of concatenations. An impure part ends the chain, because each
    /// step converts its operands before the next one is evaluated.
    fn concat_parts(&self, id: ExprId) -> Vec<ExprId> {
        let mut parts = vec![];
        let mut at = id;
        while let Expr::Binary(BinOp::Concat, a, b) = self.ast.expr(self.ast.ungroup(at)) {
            if self.ast.info(*b).impure && !parts.is_empty() {
                break;
            }
            parts.push(*b);
            at = *a;
            if self.ast.info(*b).impure {
                break;
            }
        }
        parts.push(at);
        parts.reverse();
        parts
    }

    fn expr(&mut self, id: ExprId) -> Opd {
        let id = self.ast.ungroup(id);
        let ast = self.ast;
        let m = self.mark();
        match ast.expr(id) {
            Expr::Num(x) => self.num_const(*x),
            Expr::Str(s) => self.str_const(s),
            Expr::Regex(i) => {
                self.uses_record = true;
                let d = self.freg();
                self.emit(Op::Match {
                    neg: false,
                    d,
                    a: Opd::new(Tag::Field, 0),
                    pat: Opd::new(Tag::Regex, *i),
                });
                Opd::new(Tag::F, d)
            }
            Expr::Group(_) => unreachable!("groups are skipped"),
            Expr::Var(name) => {
                let v = self.var(*name);
                if let Var::Special(sv) = v {
                    self.uses_record |= sv == Special::Nf;
                    let d = self.vreg();
                    self.emit(Op::Special { sv, d });
                    return Opd::new(Tag::V, d);
                }
                Self::var_opd(v).expect("scalar variable")
            }
            Expr::Field(e) => self.field_no(*e),
            Expr::Index(name, keys) => {
                let k = self.key(keys, false);
                let arr = self.arr(*name);
                self.release(m);
                let d = self.vreg();
                self.emit(Op::Get { d, arr, k });
                Opd::new(Tag::V, d)
            }
            Expr::Unary(op, e) => {
                if *op == UnOp::Not {
                    let a = self.expr(*e);
                    self.release(m);
                    let d = self.freg();
                    self.emit(Op::Not { d, a });
                    return Opd::new(Tag::F, d);
                }
                if let (UnOp::Neg, Expr::Num(x)) = (op, ast.expr(ast.ungroup(*e))) {
                    return self.num_const(-x);
                }
                let a = self.num(*e);
                if *op == UnOp::Plus && self.is_num(a) {
                    return a;
                }
                self.release(m);
                let d = self.freg();
                self.emit(if *op == UnOp::Neg {
                    Op::Neg { d, a }
                } else {
                    Op::ToNum { d, a }
                });
                Opd::new(Tag::F, d)
            }
            Expr::Binary(BinOp::Arith(op), a, b) => {
                let (a, b) = self.pair(*a, *b, true);
                self.release(m);
                let d = self.freg();
                self.emit(Op::Arith { op: *op, d, a, b });
                Opd::new(Tag::F, d)
            }
            Expr::Binary(BinOp::Concat, ..) => {
                let parts = self.concat_parts(id);
                let parts = self.list(&parts, false);
                self.release(m);
                let (at, n) = self.args(&parts);
                let d = self.vreg();
                self.emit(Op::Concat { d, at, n });
                Opd::new(Tag::V, d)
            }
            Expr::Binary(op @ (BinOp::Match | BinOp::NotMatch), a, b) => {
                let mut a = self.expr(*a);
                if ast.info(*b).impure {
                    a = self.pin(a);
                }
                let pat = self.pat(*b);
                self.release(m);
                let d = self.freg();
                self.emit(Op::Match {
                    neg: *op == BinOp::NotMatch,
                    d,
                    a,
                    pat,
                });
                Opd::new(Tag::F, d)
            }
            Expr::Binary(BinOp::And | BinOp::Or, ..) => {
                let d = self.freg();
                let (no, done) = (self.label(), self.label());
                self.branch(id, no, false);
                let one = self.num_const(1.0);
                self.emit(Op::ToNum { d, a: one });
                self.emit(Op::Jmp { t: done });
                self.place(no);
                let zero = self.num_const(0.0);
                self.emit(Op::ToNum { d, a: zero });
                self.place(done);
                Opd::new(Tag::F, d)
            }
            Expr::Rel(op, a, b) => {
                let (a, b) = self.pair(*a, *b, false);
                self.release(m);
                let d = self.freg();
                self.emit(Op::Cmp { op: *op, d, a, b });
                Opd::new(Tag::F, d)
            }
            Expr::In(keys, name) => {
                let k = self.key(keys, false);
                let arr = self.arr(*name);
                self.release(m);
                let d = self.freg();
                self.emit(Op::In { d, arr, k });
                Opd::new(Tag::F, d)
            }
            Expr::Ternary(cond, a, b) => {
                let d = Opd::new(Tag::V, self.vreg());
                let (no, done) = (self.label(), self.label());
                self.branch(*cond, no, false);
                self.value_into(d, *a);
                self.emit(Op::Jmp { t: done });
                self.place(no);
                self.value_into(d, *b);
                self.place(done);
                d
            }
            Expr::Assign(op, target, rhs) => self.assign(*op, *target, *rhs, true),
            Expr::Incr(how, target) => self.incr(*how, *target, true),
            Expr::Builtin(f, args) => self.builtin(*f, args),
            Expr::Call(name, args) => {
                let d = self.vreg();
                self.call(*name, args, d);
                Opd::new(Tag::V, d)
            }
            Expr::Getline {
                target,
                source,
                pipe,
            } => {
                self.uses_record = true;
                let impure_source = source.is_some_and(|s| ast.info(s).impure);
                let target = target.map(|t| self.lvalue(t, impure_source));
                let source = source.map(|s| self.expr(s));
                self.p.getlines.push(GetlineMeta {
                    target,
                    source,
                    pipe: *pipe,
                });
                self.release(m);
                let d = self.freg();
                let meta = self.p.getlines.len() as u32 - 1;
                self.emit(Op::Getline { d, meta });
                Opd::new(Tag::F, d)
            }
        }
    }

    /// Evaluates into the variable operand `to`.
    fn value_into(&mut self, to: Opd, e: ExprId) {
        let m = self.mark();
        let a = self.expr(e);
        self.store(Place::Var(to), a, true);
        self.release(m);
    }

    /// Jumps to `t` when the truth of `id` equals `want`.
    fn branch(&mut self, id: ExprId, t: u32, want: bool) {
        let ast = self.ast;
        let id = ast.ungroup(id);
        let m = self.mark();
        match ast.expr(id) {
            Expr::Unary(UnOp::Not, e) => self.branch(*e, t, !want),
            Expr::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
                // The left side alone decides when it is false for `&&` or true for `||`.
                let decides = *op == BinOp::Or;
                if want == decides {
                    self.branch(*a, t, want);
                    self.branch(*b, t, want);
                } else {
                    let skip = self.label();
                    self.branch(*a, skip, decides);
                    self.branch(*b, t, want);
                    self.place(skip);
                }
            }
            Expr::Rel(op, a, b) => {
                let (a, b) = self.pair(*a, *b, false);
                self.emit(Op::JCmp {
                    op: *op,
                    want,
                    a,
                    b,
                    t,
                });
            }
            _ => {
                let a = self.expr(id);
                self.emit(Op::JTrue { want, a, t });
            }
        }
        self.release(m);
    }

    // ---- Assignment ----

    fn lvalue(&mut self, id: ExprId, later: bool) -> Place {
        let ast = self.ast;
        match ast.expr(ast.ungroup(id)) {
            Expr::Var(name) => match self.var(*name) {
                Var::Special(sv) => {
                    self.uses_record |= sv == Special::Nf;
                    Place::Special(sv)
                }
                v => Place::Var(Self::var_opd(v).expect("scalar variable")),
            },
            Expr::Field(e) => {
                if let Expr::Num(_) = ast.expr(ast.ungroup(*e)) {
                    return Place::Field(self.field_no(*e));
                }
                // The range check belongs to the access, not to the subscript.
                self.uses_record = true;
                self.p.last_field = usize::MAX;
                let m = self.mark();
                let a = self.num(*e);
                if a.tag() == Tag::F {
                    return Place::Field(a);
                }
                self.release(m);
                let d = self.freg();
                self.emit(Op::ToNum { d, a });
                Place::Field(Opd::new(Tag::F, d))
            }
            Expr::Index(name, keys) => {
                let k = self.key(keys, later);
                Place::Elem(self.arr(*name), k)
            }
            _ => unreachable!("the parser checks assignment targets"),
        }
    }

    /// Stores `a`. `last` allows moving out of a temporary.
    fn store(&mut self, to: Place, a: Opd, last: bool) {
        self.emit(match to {
            Place::Var(to) if last && self.is_temp(a) => Op::Move {
                to,
                from: a.index() as u32,
            },
            Place::Var(to) => Op::Set { to, a },
            Place::Special(sv) => Op::SetSpecial { sv, a },
            Place::Field(k) => Op::SetField { k, a },
            Place::Elem(arr, k) => Op::Put { arr, k, a },
        });
    }

    /// Current numeric value of a place in a register.
    fn load_num(&mut self, p: Place) -> Opd {
        let d = match p {
            Place::Field(k) if k.tag() == Tag::F => {
                let d = self.freg();
                self.emit(Op::FieldNo { d, a: k });
                self.emit(Op::ToNum {
                    d,
                    a: Opd::new(Tag::FieldAt, d),
                });
                d
            }
            Place::Var(a) | Place::Field(a) => {
                let d = self.freg();
                self.emit(Op::ToNum { d, a });
                d
            }
            Place::Special(sv) => {
                let d = self.freg();
                self.emit(Op::SpecialNum { sv, d });
                d
            }
            Place::Elem(arr, k) => {
                let d = self.freg();
                self.emit(Op::GetNum { d, arr, k });
                d
            }
        };
        Opd::new(Tag::F, d)
    }

    fn assign(&mut self, op: Option<ArithOp>, target: ExprId, rhs: ExprId, need: bool) -> Opd {
        let info = self.ast.info(rhs);
        let place = self.lvalue(target, info.impure);
        let Some(op) = op else {
            if let Place::Var(to) = place
                && self.append(to, rhs)
            {
                return to;
            }
            let mut a = self.expr(rhs);
            if need && matches!(place, Place::Field(_) | Place::Special(_)) {
                a = self.pin(a);
            }
            self.store(place, a, !need);
            return a;
        };
        match place {
            Place::Var(to) if !info.impure => {
                let b = self.num(rhs);
                let d = if need { self.freg() } else { NONE };
                self.emit(Op::Aug { op, to, b, d });
                return Opd::new(Tag::F, if need { d } else { 0 });
            }
            // A plain `+=` statement creates the element only after evaluating the right
            // side; other operators read the element first.
            Place::Elem(arr, k)
                if !need && (op == ArithOp::Add || !(info.impure || info.arrays)) =>
            {
                let b = self.num(rhs);
                self.emit(Op::AugElem { op, arr, k, b });
                return Opd::new(Tag::F, 0);
            }
            _ => {}
        }
        let a = self.load_num(place);
        let b = self.num(rhs);
        let d = a.index() as u32;
        self.emit(Op::Arith { op, d, a, b });
        self.store(place, a, false);
        a
    }

    /// Compiles `s = s x y` as an append. The other parts must not read `s` after it has
    /// started to change, so they may not mention it.
    fn append(&mut self, to: Opd, rhs: ExprId) -> bool {
        let ast = self.ast;
        if ast.info(rhs).impure
            || !matches!(ast.expr(ast.ungroup(rhs)), Expr::Binary(BinOp::Concat, ..))
        {
            return false;
        }
        let parts = self.concat_parts(rhs);
        let is_target = |c: &mut Self, e| match ast.expr(ast.ungroup(e)) {
            Expr::Var(n) => {
                let v = c.var(*n);
                Self::var_opd(v) == Some(to)
            }
            _ => false,
        };
        if !is_target(self, parts[0]) || parts[1..].iter().any(|p| is_target(self, *p)) {
            return false;
        }
        let parts = self.list(&parts[1..], false);
        let (at, n) = self.args(&parts);
        self.emit(Op::Append { to, at, n });
        true
    }

    fn incr(&mut self, how: Incr, target: ExprId, need: bool) -> Opd {
        let m = self.mark();
        let place = self.lvalue(target, false);
        if let Place::Special(sv) = place {
            let old = self.load_num(place);
            let one = self.num_const(1.0);
            let d = self.freg();
            let op = if matches!(how, Incr::PreInc | Incr::PostInc) {
                ArithOp::Add
            } else {
                ArithOp::Sub
            };
            self.emit(Op::Arith {
                op,
                d,
                a: old,
                b: one,
            });
            let new = Opd::new(Tag::F, d);
            self.emit(Op::SetSpecial { sv, a: new });
            return if matches!(how, Incr::PostInc | Incr::PostDec) {
                old
            } else {
                new
            };
        }
        self.release(m);
        let d = if need { self.freg() } else { NONE };
        self.emit(match place {
            Place::Var(to) => Op::Incr { how, to, d },
            Place::Field(k) => Op::IncrField { how, k, d },
            Place::Elem(arr, k) => Op::IncrElem { how, arr, k, d },
            Place::Special(_) => unreachable!("handled above"),
        });
        Opd::new(Tag::F, if need { d } else { 0 })
    }

    // ---- Calls ----

    fn builtin(&mut self, f: Func, args: &[ExprId]) -> Opd {
        let ast = self.ast;
        let m = self.mark();
        match f {
            Func::Sub | Func::Gsub => {
                let target_impure = args.get(2).is_some_and(|t| ast.info(*t).impure);
                let mut pat = self.pat(args[0]);
                if target_impure || ast.info(args[1]).impure {
                    pat = self.pin(pat);
                }
                let mut repl = self.expr(args[1]);
                if target_impure {
                    repl = self.pin(repl);
                }
                let target = match args.get(2) {
                    Some(t) => self.lvalue(*t, false),
                    None => {
                        self.uses_record = true;
                        Place::Field(Opd::new(Tag::Field, 0))
                    }
                };
                self.p.subs.push(SubMeta {
                    global: f == Func::Gsub,
                    pat,
                    repl,
                    target,
                });
                self.release(m);
                let d = self.freg();
                let meta = self.p.subs.len() as u32 - 1;
                self.emit(Op::Sub { d, meta });
                Opd::new(Tag::F, d)
            }
            Func::Split => {
                let Expr::Var(name) = ast.expr(ast.ungroup(args[1])) else {
                    unreachable!("the parser checks the array argument")
                };
                let arr = self.arr(*name);
                let mut src = self.expr(args[0]);
                let sep = match args.get(2).map(|e| (e, ast.expr(ast.ungroup(*e)))) {
                    None => Sep::Fs,
                    Some((_, Expr::Regex(i))) => Sep::Lit(*i),
                    Some((e, _)) => {
                        if ast.info(*e).impure {
                            src = self.pin(src);
                        }
                        Sep::Dyn(self.expr(*e))
                    }
                };
                self.p.splits.push(SplitMeta { src, arr, sep });
                self.release(m);
                let d = self.freg();
                let meta = self.p.splits.len() as u32 - 1;
                self.emit(Op::Split { d, meta });
                Opd::new(Tag::F, d)
            }
            Func::Match => {
                let mut a = self.expr(args[0]);
                if ast.info(args[1]).impure {
                    a = self.pin(a);
                }
                let pat = self.pat(args[1]);
                self.release(m);
                let d = self.freg();
                self.emit(Op::MatchPos { d, a, pat });
                Opd::new(Tag::F, d)
            }
            Func::Length if args.is_empty() => {
                self.uses_record = true;
                let (at, n) = self.args(&[Opd::new(Tag::Field, 0)]);
                let d = self.freg();
                self.emit(Op::Num { f, d, at, n });
                Opd::new(Tag::F, d)
            }
            Func::Length if self.array_arg(args[0]).is_some() => {
                let arr = self.array_arg(args[0]).expect("just checked");
                let d = self.freg();
                self.emit(Op::Count { d, arr });
                Opd::new(Tag::F, d)
            }
            _ => {
                let v = self.list(args, false);
                self.release(m);
                let (at, n) = self.args(&v);
                if matches!(
                    f,
                    Func::Sprintf | Func::Substr | Func::Tolower | Func::Toupper
                ) {
                    let d = self.vreg();
                    self.emit(if f == Func::Sprintf {
                        Op::Sprintf { d, at, n }
                    } else {
                        Op::Text { f, d, at, n }
                    });
                    Opd::new(Tag::V, d)
                } else {
                    let d = self.freg();
                    self.emit(Op::Num { f, d, at, n });
                    Opd::new(Tag::F, d)
                }
            }
        }
    }

    /// The array that a bare name denotes, if it is one.
    fn array_arg(&mut self, e: ExprId) -> Option<Arr> {
        let Expr::Var(name) = self.ast.expr(self.ast.ungroup(e)) else {
            return None;
        };
        let v = self.var(*name);
        (self.sym.kind(self.func, v) == Kind::Array).then(|| self.arr(*name))
    }

    fn call(&mut self, name: Name, args: &[ExprId], d: u32) {
        let func = self.sym.funcs[&name];
        let kinds = &self.sym.local_kinds[func];
        let last = args.iter().rposition(|e| self.ast.info(*e).impure);
        let mut out = vec![];
        for (i, e) in args.iter().enumerate() {
            if let Some(arr) = self.array_arg(*e) {
                out.push(Arg::Arr(arr));
                continue;
            }
            let mut o = self.expr(*e);
            if last.is_some_and(|l| i < l) {
                o = self.pin(o);
            }
            out.push(if i < kinds.len() {
                Arg::Val(o)
            } else {
                Arg::Unused
            });
        }
        self.p.calls.push(CallMeta {
            func: func as u32,
            args: out,
        });
        let meta = self.p.calls.len() as u32 - 1;
        self.emit(Op::Call { d, meta });
    }

    // ---- Statements ----

    /// Evaluates for side effects only.
    fn effect(&mut self, id: ExprId) {
        let ast = self.ast;
        let id = ast.ungroup(id);
        match ast.expr(id) {
            Expr::Assign(op, t, r) => {
                self.assign(*op, *t, *r, false);
            }
            Expr::Incr(how, t) => {
                self.incr(*how, *t, false);
            }
            _ => {
                self.expr(id);
            }
        }
    }

    fn print_record(&mut self) {
        self.uses_record = true;
        let target = self.none();
        self.emit(Op::Print {
            redir: Redir::None,
            at: 0,
            n: 0,
            target,
        });
    }

    fn rule(&mut self, r: &Rule) {
        let skip = self.label();
        match r.pat {
            Pattern::Always => {}
            Pattern::Single(e) => self.branch(e, skip, false),
            Pattern::Range(a, b) => {
                let id = self.p.ranges as u32;
                self.p.ranges += 1;
                let (active, keep) = (self.label(), self.label());
                self.emit(Op::JRange { id, t: active });
                self.branch(a, skip, false);
                self.emit(Op::SetRange { id, on: true });
                self.place(active);
                self.branch(b, keep, false);
                self.emit(Op::SetRange { id, on: false });
                self.place(keep);
            }
        }
        match r.action {
            Some(s) => self.stmt(s),
            None => self.print_record(),
        }
        self.place(skip);
    }

    /// A program with one `/literal/` rule can search the input buffer directly.
    fn only_literal(&self) -> Option<u32> {
        let [r] = &self.ast.rules[..] else {
            return None;
        };
        let Pattern::Single(e) = r.pat else {
            return None;
        };
        let Expr::Binary(BinOp::Match, a, b) = self.ast.expr(self.ast.ungroup(e)) else {
            return None;
        };
        let zero = match self.ast.expr(self.ast.ungroup(*a)) {
            Expr::Field(k) => {
                matches!(self.ast.expr(self.ast.ungroup(*k)), Expr::Num(x) if *x == 0.0)
            }
            _ => false,
        };
        match self.ast.expr(self.ast.ungroup(*b)) {
            Expr::Regex(i) if zero => Some(*i),
            _ => None,
        }
    }

    fn end_iters(&mut self, down_to: usize) {
        for _ in down_to..self.iters {
            self.emit(Op::IterEnd);
        }
    }

    fn body(&mut self, brk: u32, cont: u32, s: StmtId) {
        let iters = self.iters;
        self.loops.push(Loop { brk, cont, iters });
        self.stmt(s);
        self.loops.pop();
    }

    fn stmt(&mut self, id: StmtId) {
        let ast = self.ast;
        let m = self.mark();
        match ast.stmt(id) {
            Stmt::Empty => {}
            Stmt::Expr(e) => self.effect(*e),
            Stmt::Block(v) => v.iter().for_each(|s| self.stmt(*s)),
            Stmt::Print {
                printf,
                args,
                redir,
                target,
            } => {
                let later = target.is_some_and(|t| ast.info(t).impure);
                if args.is_empty() {
                    self.uses_record = true;
                }
                let v = self.list(args, later);
                let target = match target {
                    Some(t) => self.expr(*t),
                    None => self.none(),
                };
                let (at, n) = self.args(&v);
                let redir = *redir;
                self.emit(if *printf {
                    Op::Printf {
                        redir,
                        at,
                        n,
                        target,
                    }
                } else {
                    Op::Print {
                        redir,
                        at,
                        n,
                        target,
                    }
                });
            }
            Stmt::If(cond, a, b) => {
                let no = self.label();
                self.branch(*cond, no, false);
                self.stmt(*a);
                if let Some(b) = b {
                    let done = self.label();
                    self.emit(Op::Jmp { t: done });
                    self.place(no);
                    self.stmt(*b);
                    self.place(done);
                } else {
                    self.place(no);
                }
            }
            Stmt::While(cond, body) => {
                // The test is repeated at the bottom to save a jump per iteration.
                let (top, cont, brk) = (self.label(), self.label(), self.label());
                self.branch(*cond, brk, false);
                self.place(top);
                self.body(brk, cont, *body);
                self.place(cont);
                self.branch(*cond, top, true);
                self.place(brk);
            }
            Stmt::DoWhile(body, cond) => {
                let (top, cont, brk) = (self.label(), self.label(), self.label());
                self.place(top);
                self.body(brk, cont, *body);
                self.place(cont);
                self.branch(*cond, top, true);
                self.place(brk);
            }
            Stmt::For(init, cond, post, body) => {
                let (top, cont, brk) = (self.label(), self.label(), self.label());
                if let Some(s) = init {
                    self.stmt(*s);
                }
                if let Some(c) = cond {
                    self.branch(*c, brk, false);
                }
                self.place(top);
                self.body(brk, cont, *body);
                self.place(cont);
                if let Some(s) = post {
                    self.stmt(*s);
                }
                match cond {
                    Some(c) => self.branch(*c, top, true),
                    None => self.emit(Op::Jmp { t: top }),
                }
                self.place(brk);
            }
            Stmt::ForIn(var, arr, body) => {
                let arr = self.arr(*arr);
                let (next, brk) = (self.label(), self.label());
                self.emit(Op::IterStart { arr });
                self.iters += 1;
                self.place(next);
                match self.var(*var) {
                    Var::Special(sv) => {
                        let a = Opd::new(Tag::V, self.vreg());
                        self.emit(Op::IterNext { to: a, t: brk });
                        self.emit(Op::SetSpecial { sv, a });
                    }
                    v => {
                        let to = Self::var_opd(v).expect("scalar variable");
                        self.emit(Op::IterNext { to, t: brk });
                    }
                }
                self.body(brk, next, *body);
                self.emit(Op::Jmp { t: next });
                self.place(brk);
                self.emit(Op::IterEnd);
                self.iters -= 1;
            }
            Stmt::Delete(name, keys) => {
                let k = self.key(keys, false);
                let arr = self.arr(*name);
                self.emit(Op::Delete { arr, k });
            }
            Stmt::DeleteAll(name) => {
                let arr = self.arr(*name);
                self.emit(Op::Clear { arr });
            }
            Stmt::Break | Stmt::Continue => {
                let l = self.loops.last().expect("the parser checks loop nesting");
                let (iters, brk, cont) = (l.iters, l.brk, l.cont);
                self.end_iters(iters);
                let t = if matches!(ast.stmt(id), Stmt::Break) {
                    brk
                } else {
                    cont
                };
                self.emit(Op::Jmp { t });
            }
            // These leave the frame, which also ends its iterations.
            Stmt::Next => self.emit(Op::Next),
            Stmt::Nextfile => self.emit(Op::NextFile),
            Stmt::Exit(None) => self.emit(Op::ExitSame),
            Stmt::Exit(Some(e)) => {
                let a = self.num(*e);
                self.emit(Op::Exit { a });
            }
            Stmt::Return(e) => {
                let a = match e {
                    Some(e) => self.expr(*e),
                    None => self.none(),
                };
                self.emit(Op::Return { a });
            }
        }
        self.release(m);
    }
}
