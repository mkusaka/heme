//! Syntax tree to bytecode.
//!
//! Operands are read when an instruction runs, not when they are compiled. If a later
//! operand of the same instruction can change variables or the record, the earlier ones
//! are copied to temporaries first (`pin`), which keeps left-to-right evaluation.

use hashbrown::HashMap;

use crate::ast::*;
use crate::code::*;
use crate::lru;
use crate::opt::{self, Role, Unit};
use crate::prefilter;
use crate::symbols::{CompileError, Kind, Symbols, Var};

struct Loop {
    brk: u32,
    cont: u32,
    iters: usize,
}

struct Compiler<'a> {
    ast: &'a Ast,
    sym: &'a Symbols,
    p: Program,
    func: Option<usize>,
    /// Number of labels.
    labels: u32,
    loops: Vec<Loop>,
    iters: usize,
    /// Registers in use. They are never reused here; `opt` assigns the final ones.
    v: u32,
    f: u32,
    params: u32,
    num_consts: HashMap<u64, Opd>,
    str_consts: HashMap<Vec<u8>, Opd>,
    uses_record: bool,
    /// More than one field, or their number, matters.
    many_fields: bool,
    too_big: bool,
    /// Marks the body of the only rule when its condition can be skipped.
    body: Option<u32>,
}

pub fn compile(ast: &Ast, utf8: bool, posix: bool) -> Result<Program, CompileError> {
    let sym = Symbols::new(ast)?;
    let regex_bytes = regex_bytes(ast)?;
    let mut c = Compiler {
        ast,
        sym: &sym,
        p: Program::default(),
        func: None,
        labels: 0,
        loops: vec![],
        iters: 0,
        v: 0,
        f: 0,
        params: 0,
        num_consts: HashMap::new(),
        str_consts: HashMap::new(),
        uses_record: false,
        many_fields: false,
        too_big: false,
        body: None,
    };
    c.p.globals = sym
        .globals
        .iter()
        .zip(&sym.global_kinds)
        .map(|(n, k)| (ast.name(*n).to_string(), *k == Kind::Array))
        .collect();
    let mut units = vec![];
    if !ast.begins.is_empty() {
        units.push((
            Role::Begin,
            c.unit(0, |c| ast.begins.iter().for_each(|s| c.stmt(*s))),
        ));
    }
    if !ast.rules.is_empty() {
        let (needs, exact) = prefilter::find(ast, utf8, posix);
        c.p.prefilter = needs;
        c.body = exact.then(|| c.label());
        units.push((
            Role::Main,
            c.unit(0, |c| ast.rules.iter().for_each(|r| c.rule(r))),
        ));
    }
    c.uses_record = false;
    if !ast.ends.is_empty() {
        units.push((
            Role::End,
            c.unit(0, |c| ast.ends.iter().for_each(|s| c.stmt(*s))),
        ));
    }
    for (i, f) in ast.funcs.iter().enumerate() {
        c.func = Some(i);
        let mut u = c.unit(f.params.len() as u32, |c| {
            c.stmt(f.body);
            let none = c.none();
            c.emit(Op::Return { a: none });
        });
        u.kinds.clone_from(&sym.local_kinds[i]);
        units.push((Role::Func, u));
        c.p.func_names.push(ast.name(f.name).to_string());
    }
    c.p.end_uses_record = c.uses_record && !ast.ends.is_empty();
    c.p.only_field = Some(c.p.last_field).filter(|k| *k > 0 && !c.many_fields);
    c.p.regexes = ast.regexes.iter().map(|r| r.text.clone()).collect();
    c.p.regex_bytes = regex_bytes;
    if c.too_big || c.p.globals.len() >= INDEX_LIMIT || c.p.args.len() >= INDEX_LIMIT {
        return Err(CompileError {
            line: 0,
            msg: "program too large".into(),
        });
    }
    Ok(opt::finish(c.p, units, c.labels, c.body))
}

/// The size of all regex literals together, if they fit in the cache.
fn regex_bytes(ast: &Ast) -> Result<usize, CompileError> {
    let mut seen = HashMap::new();
    let mut bytes = 0;
    for r in &ast.regexes {
        if seen.insert(&r.text, ()).is_none() {
            bytes += r.bytes;
        }
        if seen.len() > lru::MAX_ENTRIES || bytes > lru::MAX_BYTES {
            return Err(CompileError {
                line: r.line,
                msg: "regular expression cache budget exceeded".into(),
            });
        }
    }
    Ok(bytes)
}

impl Compiler<'_> {
    // ---- Emission helpers ----

    fn emit(&mut self, op: Op) {
        self.p.code.push(op);
    }

    fn unit(&mut self, params: u32, body: impl FnOnce(&mut Self)) -> Unit {
        self.params = params;
        (self.v, self.f) = (params, 0);
        body(self);
        self.emit(Op::End);
        Unit {
            code: std::mem::take(&mut self.p.code),
            params: params as usize,
            values: self.v as usize,
            nums: self.f as usize,
            kinds: vec![],
        }
    }

    fn label(&mut self) -> u32 {
        self.labels += 1;
        self.labels - 1
    }

    fn place(&mut self, label: u32) {
        self.emit(Op::Label { t: label });
    }

    fn vreg(&mut self) -> u32 {
        self.v += 1;
        self.too_big |= self.v as usize >= INDEX_LIMIT;
        self.v - 1
    }

    fn freg(&mut self) -> u32 {
        self.f += 1;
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
        self.many_fields |= v == Var::Special(Special::Nf);
        self.p.uses_nr |= matches!(v, Var::Special(Special::Nr | Special::Fnr));
        v
    }

    fn var_opd(v: Var) -> Option<Opd> {
        match v {
            Var::Local(i) => Some(Opd::new(Tag::V, i)),
            Var::Global(i) => Some(Opd::new(Tag::Global, i)),
            _ => None,
        }
    }

    fn is_open(&self, v: Var) -> bool {
        matches!(v, Var::Local(_) | Var::Global(_)) && self.sym.kind(self.func, v) == Kind::Open
    }

    /// The variable a name stands for, about to be read or assigned.
    fn scalar(&mut self, v: Var) -> Opd {
        let o = Self::var_opd(v).expect("scalar variable");
        self.check_scalar(o);
        o
    }

    fn check_scalar(&mut self, v: Opd) {
        let i = v.index() as u32;
        let (var, arr) = match v.tag() {
            Tag::Global => (Var::Global(i), Arr::shared(i)),
            Tag::V if i < self.params => (Var::Local(i), Arr::local(i)),
            _ => return,
        };
        if self.is_open(var) {
            self.emit(Op::UseScalar { v, arr });
        }
    }

    fn arr(&mut self, name: Name) -> Arr {
        let v = self.var(name);
        let arr = self.arr_name(v);
        if self.is_open(v) {
            let v = Self::var_opd(v).expect("local or global");
            self.emit(Op::UseArray { v, arr });
        }
        arr
    }

    fn arr_name(&self, v: Var) -> Arr {
        match v {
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
        let parts = self.list(keys, false);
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
                let k = self.key(keys, false);
                let arr = self.arr(*name);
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
            let k = *x as usize;
            if k > 0 {
                self.many_fields |= self.p.last_field != 0 && self.p.last_field != k;
                self.p.last_field = self.p.last_field.max(k);
            }
            return Opd::new(Tag::Field, *x as u32);
        }
        self.p.last_field = usize::MAX;
        self.many_fields = true;
        let a = self.num(e);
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
                self.scalar(v)
            }
            Expr::Field(e) => self.field_no(*e),
            Expr::Index(name, keys) => {
                let k = self.key(keys, false);
                let arr = self.arr(*name);
                let d = self.vreg();
                self.emit(Op::Get { d, arr, k });
                Opd::new(Tag::V, d)
            }
            Expr::Unary(op, e) => {
                if *op == UnOp::Not {
                    let a = self.expr(*e);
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
                let d = self.freg();
                self.emit(Op::Arith { op: *op, d, a, b });
                Opd::new(Tag::F, d)
            }
            Expr::Binary(BinOp::Concat, ..) => {
                let parts = self.concat_parts(id);
                let parts = self.list(&parts, false);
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
                let d = self.freg();
                self.emit(Op::Cmp { op: *op, d, a, b });
                Opd::new(Tag::F, d)
            }
            Expr::In(keys, name) => {
                let k = self.key(keys, false);
                let arr = self.arr(*name);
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
                let impure_source = source.is_some_and(|s| ast.info(s).impure);
                let uses_nr = self.p.uses_nr;
                let target = target.map(|t| self.lvalue(t, impure_source));
                if matches!(target, Some(Place::Special(_))) {
                    // Counting records matters only to someone who reads the count.
                    self.p.uses_nr = uses_nr;
                }
                let source = source.map(|s| self.expr(s));
                self.p.getlines.push(GetlineMeta {
                    target,
                    source,
                    pipe: *pipe,
                });
                let d = self.freg();
                let meta = self.p.getlines.len() as u32 - 1;
                self.emit(Op::Getline { d, meta });
                Opd::new(Tag::F, d)
            }
        }
    }

    /// Evaluates into the variable operand `to`.
    fn value_into(&mut self, to: Opd, e: ExprId) {
        let a = self.expr(e);
        self.store(Place::Var(to), a, true);
    }

    /// Jumps to `t` when the truth of `id` equals `want`.
    fn branch(&mut self, id: ExprId, t: u32, want: bool) {
        let ast = self.ast;
        let id = ast.ungroup(id);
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
                v => Place::Var(self.scalar(v)),
            },
            Expr::Field(e) => {
                self.many_fields = true;
                if let Expr::Num(_) = ast.expr(ast.ungroup(*e)) {
                    return Place::Field(self.field_no(*e));
                }
                // The range check belongs to the access, not to the subscript.
                self.uses_record = true;
                self.p.last_field = usize::MAX;
                let a = self.num(*e);
                if a.tag() == Tag::F {
                    return Place::Field(a);
                }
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
        if let Place::Var(to) = to {
            // The value may come from a call that made the name an array.
            self.check_scalar(to);
        }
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
            Func::Length if self.open_name(args[0]).is_some() => {
                let v = self.open_name(args[0]).expect("just checked");
                let arr = self.arr_name(v);
                let (d, is) = (self.freg(), self.freg());
                let (no, done) = (self.label(), self.label());
                self.emit(Op::IsArray { d: is, arr });
                self.emit(Op::JTrue {
                    want: false,
                    a: Opd::new(Tag::F, is),
                    t: no,
                });
                self.emit(Op::Count { d, arr });
                self.emit(Op::Jmp { t: done });
                self.place(no);
                let (at, n) = self.args(&[Self::var_opd(v).expect("local or global")]);
                self.emit(Op::Num { f, d, at, n });
                self.place(done);
                Opd::new(Tag::F, d)
            }
            _ => {
                let v = self.list(args, false);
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

    /// The variable that a bare name denotes, if its kind is open.
    fn open_name(&mut self, e: ExprId) -> Option<Var> {
        let Expr::Var(name) = self.ast.expr(self.ast.ungroup(e)) else {
            return None;
        };
        let v = self.var(*name);
        self.is_open(v).then_some(v)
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
            if let Some(v) = self.open_name(*e) {
                let mut o = Self::var_opd(v).expect("local or global");
                if last.is_some_and(|l| i < l) {
                    o = self.pin(o);
                }
                out.push(if i < kinds.len() {
                    Arg::Open(o, self.arr_name(v))
                } else {
                    Arg::Unused
                });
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
        let mut action = r.action;
        if let Some((cond, body)) = prefilter::guarded(self.ast, r) {
            self.branch(cond, skip, false);
            if let Some(l) = self.body {
                self.place(l);
            }
            action = body;
        } else if let Pattern::Range(a, b) = r.pat {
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
        match action {
            Some(s) => self.stmt(s),
            None => self.print_record(),
        }
        self.place(skip);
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
                        ln: false,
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
                        let to = self.scalar(v);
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
                self.end_iters(0);
                self.emit(Op::Return { a });
            }
        }
    }
}
