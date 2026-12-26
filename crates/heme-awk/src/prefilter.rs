//! Which records can matter to the main rules, decided from the text they must contain.
//!
//! Every rule condition yields literals that any matching record contains. The union over
//! all rules tells which records can be skipped without being split off, let alone parsed.
//! When the literals decide the only condition exactly, its test is skipped as well.

use heme_regex::Teddy;
use memchr::memmem::Finder;

use crate::ast::*;
use crate::regex;

const MAX_ALL: usize = 4;
pub const MAX_ANY: usize = 16;

/// What a record must contain for something to happen.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Prefilter {
    /// Nothing is known.
    #[default]
    Any,
    /// No record matters.
    Never,
    Lit(Vec<u8>),
    All(Vec<Vec<u8>>),
    AnyOf(Vec<Vec<u8>>),
}

/// A prefilter, and whether passing it means that the condition holds.
type Found = (Prefilter, bool);

const UNKNOWN: Found = (Prefilter::Any, false);

pub fn is_safe(needle: &[u8], utf8: bool) -> bool {
    !needle.is_empty() && !needle.contains(&b'\n') && (!utf8 || std::str::from_utf8(needle).is_ok())
}

fn sanitize((p, exact): Found, utf8: bool) -> Found {
    match p {
        Prefilter::Lit(s) if !is_safe(&s, utf8) => UNKNOWN,
        Prefilter::All(mut v) => {
            v.retain(|s| is_safe(s, utf8));
            v.truncate(MAX_ALL);
            (all_of(v), false)
        }
        Prefilter::AnyOf(v) if v.iter().any(|s| !is_safe(s, utf8)) => UNKNOWN,
        p => (p, exact),
    }
}

fn all_of(mut v: Vec<Vec<u8>>) -> Prefilter {
    match v.len() {
        0 => Prefilter::Any,
        1 => Prefilter::Lit(v.remove(0)),
        _ => Prefilter::All(v),
    }
}

/// Adds the needles of `p` to `out`. Returns false if some do not fit.
fn add(out: &mut Vec<Vec<u8>>, p: &Prefilter, max: usize) -> bool {
    let needles = match p {
        Prefilter::Lit(s) => std::slice::from_ref(s),
        Prefilter::All(v) | Prefilter::AnyOf(v) => v,
        Prefilter::Any | Prefilter::Never => return false,
    };
    needles.iter().all(|s| {
        let known = out.contains(s);
        if !known && out.len() < max {
            out.push(s.clone());
            return true;
        }
        known
    })
}

/// Both conditions must hold.
fn meet(a: Found, b: Found) -> Found {
    use Prefilter::*;
    match (&a.0, &b.0) {
        (Never, _) | (_, Never) => (Never, true),
        (Any, _) => (b.0, false),
        (_, Any) | (AnyOf(_), _) => (a.0, false),
        _ => {
            let mut v = vec![];
            let mut whole = add(&mut v, &a.0, MAX_ALL);
            whole &= !matches!(b.0, AnyOf(_)) && add(&mut v, &b.0, MAX_ALL);
            let exact = a.1 && b.1 && whole && v.len() == 1;
            (all_of(v), exact)
        }
    }
}

/// Either condition may hold.
fn join(a: Found, b: Found) -> Found {
    use Prefilter::*;
    match (&a.0, &b.0) {
        (Never, _) => return b,
        (_, Never) => return a,
        (Lit(_) | AnyOf(_), Lit(_) | AnyOf(_)) => {}
        _ => return UNKNOWN,
    }
    let mut v = vec![];
    if !add(&mut v, &a.0, MAX_ANY) || !add(&mut v, &b.0, MAX_ANY) {
        return UNKNOWN;
    }
    let exact = a.1 && b.1;
    if v.len() == 1 {
        (Lit(v.remove(0)), exact)
    } else {
        (AnyOf(v), exact)
    }
}

/// What running a function can do beyond returning a value.
#[derive(Clone, Copy, Default, PartialEq)]
struct Effects {
    /// Changes `$0`, a field, or how records are split and joined.
    record: bool,
    /// Has any effect at all, or can fail.
    any: bool,
}

struct Finding<'a> {
    ast: &'a Ast,
    utf8: bool,
    posix: bool,
    funcs: hashbrown::HashMap<Name, (usize, Effects)>,
}

/// Calls `f` for every expression below `root`, in no particular order.
fn each_expr(ast: &Ast, roots: &[ExprId], f: &mut impl FnMut(&Expr)) {
    let mut stack = roots.to_vec();
    while let Some(id) = stack.pop() {
        let e = ast.expr(id);
        f(e);
        match e {
            Expr::Num(_) | Expr::Str(_) | Expr::Regex(_) | Expr::Var(_) => {}
            Expr::Group(a) | Expr::Field(a) | Expr::Unary(_, a) | Expr::Incr(_, a) => {
                stack.push(*a);
            }
            Expr::Binary(_, a, b) | Expr::Rel(_, a, b) | Expr::Assign(_, a, b) => {
                stack.extend([*a, *b]);
            }
            Expr::Ternary(a, b, c) => stack.extend([*a, *b, *c]),
            Expr::Index(_, v) | Expr::In(v, _) | Expr::Builtin(_, v) | Expr::Call(_, v) => {
                stack.extend(v);
            }
            Expr::Getline { target, source, .. } => stack.extend(target.iter().chain(source)),
        }
    }
}

/// Calls `on_stmt` for every statement below `root` and `on_expr` for every expression.
fn each_stmt(
    ast: &Ast,
    root: StmtId,
    on_stmt: &mut impl FnMut(&Stmt),
    on_expr: &mut impl FnMut(&Expr),
) {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let s = ast.stmt(id);
        on_stmt(s);
        let mut es: Vec<ExprId> = vec![];
        match s {
            Stmt::Expr(e) => es.push(*e),
            Stmt::Block(v) => stack.extend(v),
            Stmt::Print { args, target, .. } => es.extend(args.iter().chain(target)),
            Stmt::If(c, a, b) => {
                es.push(*c);
                stack.push(*a);
                stack.extend(b);
            }
            Stmt::While(c, b) | Stmt::DoWhile(b, c) => {
                es.push(*c);
                stack.push(*b);
            }
            Stmt::For(init, c, post, b) => {
                es.extend(c);
                stack.extend(init.iter().chain(post));
                stack.push(*b);
            }
            Stmt::ForIn(_, _, b) => stack.push(*b),
            Stmt::Delete(_, k) => es.extend(k),
            Stmt::Exit(e) | Stmt::Return(e) => es.extend(e),
            Stmt::DeleteAll(_)
            | Stmt::Empty
            | Stmt::Break
            | Stmt::Continue
            | Stmt::Next
            | Stmt::Nextfile => {}
        }
        each_expr(ast, &es, on_expr);
    }
}

impl<'a> Finding<'a> {
    fn new(ast: &'a Ast, utf8: bool, posix: bool) -> Finding<'a> {
        let funcs = ast.funcs.iter().enumerate();
        let mut me = Finding {
            ast,
            utf8,
            posix,
            funcs: funcs
                .map(|(i, f)| (f.name, (i, Effects::default())))
                .collect(),
        };
        // Calls are only as harmless as the functions they reach.
        loop {
            let mut changed = false;
            for f in &ast.funcs {
                let e = me.func_effects(f);
                let old = me.funcs.get_mut(&f.name).expect("every function is listed");
                changed |= old.1 != e;
                old.1 = e;
            }
            if !changed {
                return me;
            }
        }
    }

    fn is_param(f: &FnDef, n: Name) -> bool {
        f.params.contains(&n)
    }

    fn func_effects(&self, f: &FnDef) -> Effects {
        let any = std::cell::Cell::new(false);
        let mut record = false;
        each_stmt(
            self.ast,
            f.body,
            &mut |s| {
                any.set(
                    any.get()
                        | matches!(
                            s,
                            Stmt::Print { .. }
                                | Stmt::Delete(..)
                                | Stmt::DeleteAll(_)
                                | Stmt::Next
                                | Stmt::Nextfile
                                | Stmt::Exit(_)
                                | Stmt::ForIn(..)
                        ),
                );
            },
            &mut |e| {
                record |= self.changes_record(e);
                any.set(any.get() | !self.is_harmless(e, Some(f)));
            },
        );
        Effects {
            record,
            any: any.get(),
        }
    }

    /// Whether assigning to `target` can change the record or its splitting.
    fn is_record_place(&self, target: ExprId) -> bool {
        match self.ast.expr(self.ast.ungroup(target)) {
            Expr::Field(_) => true,
            Expr::Var(n) => matches!(self.ast.name(*n), "NF" | "FS" | "RS" | "OFS" | "CONVFMT"),
            _ => false,
        }
    }

    /// Whether this expression, apart from its operands, can change the record.
    fn changes_record(&self, e: &Expr) -> bool {
        match e {
            Expr::Assign(_, t, _) | Expr::Incr(_, t) => self.is_record_place(*t),
            Expr::Builtin(Func::Sub | Func::Gsub, args) => {
                args.get(2).is_none_or(|t| self.is_record_place(*t))
            }
            Expr::Call(n, _) => self.funcs.get(n).is_none_or(|f| f.1.record),
            Expr::Getline { .. } => true,
            _ => false,
        }
    }

    /// Whether evaluating this expression, apart from its operands, cannot fail or change
    /// anything. Inside `within`, its own scalar variables may change.
    fn is_harmless(&self, e: &Expr, within: Option<&FnDef>) -> bool {
        let ast = self.ast;
        match e {
            Expr::Num(_) | Expr::Str(_) | Expr::Regex(_) | Expr::Var(_) => true,
            Expr::Group(_) | Expr::Unary(..) | Expr::Rel(..) | Expr::In(..) => true,
            Expr::Ternary(..) => true,
            Expr::Field(k) => self.const_field(*k).is_some(),
            Expr::Binary(op, _, b) => match op {
                BinOp::Arith(ArithOp::Div | ArithOp::Mod | ArithOp::Pow) => false,
                BinOp::Match | BinOp::NotMatch => {
                    matches!(ast.expr(ast.ungroup(*b)), Expr::Regex(_))
                }
                _ => true,
            },
            Expr::Builtin(f, _) => matches!(
                f,
                Func::Atan2
                    | Func::Cos
                    | Func::Sin
                    | Func::Int
                    | Func::Index
                    | Func::Length
                    | Func::Substr
                    | Func::Tolower
                    | Func::Toupper
            ),
            Expr::Call(n, _) => self.funcs.get(n).is_some_and(|f| !f.1.any),
            Expr::Assign(_, t, _) | Expr::Incr(_, t) => match ast.expr(ast.ungroup(*t)) {
                Expr::Var(n) => within.is_some_and(|f| Self::is_param(f, *n)),
                _ => false,
            },
            Expr::Index(..) | Expr::Getline { .. } => false,
        }
    }

    fn is_pure(&self, e: ExprId) -> bool {
        let mut pure = true;
        each_expr(self.ast, &[e], &mut |e| pure &= self.is_harmless(e, None));
        pure
    }

    fn const_field(&self, k: ExprId) -> Option<f64> {
        match self.ast.expr(self.ast.ungroup(k)) {
            Expr::Num(x) if *x >= 0.0 && x.trunc() == *x => Some(*x),
            _ => None,
        }
    }

    fn is_record(&self, e: ExprId) -> bool {
        match self.ast.expr(self.ast.ungroup(e)) {
            Expr::Field(k) => self.const_field(*k) == Some(0.0),
            _ => false,
        }
    }

    /// The needle of `index($0, "needle")`.
    fn index_needle(&self, e: ExprId) -> Option<Vec<u8>> {
        let Expr::Builtin(Func::Index, args) = self.ast.expr(self.ast.ungroup(e)) else {
            return None;
        };
        match self.ast.expr(self.ast.ungroup(args[1])) {
            Expr::Str(s) if self.is_record(args[0]) && is_safe(s, self.utf8) => Some(s.clone()),
            _ => None,
        }
    }

    fn regex(&self, i: u32) -> Found {
        sanitize(
            regex::prefilter(&self.ast.regexes[i as usize].text, self.utf8, self.posix),
            self.utf8,
        )
    }

    fn relation(&self, op: RelOp, a: ExprId, b: ExprId) -> Found {
        let num = |e: ExprId| match self.ast.expr(self.ast.ungroup(e)) {
            Expr::Num(x) => Some(*x),
            _ => None,
        };
        // index($0, "x") > 0 and its variants.
        let found = |op, n: Option<f64>| {
            matches!(
                (op, n),
                (RelOp::Gt | RelOp::Ne, Some(0.0)) | (RelOp::Ge, Some(1.0))
            )
        };
        if found(op, num(b))
            && let Some(s) = self.index_needle(a)
        {
            return (Prefilter::Lit(s), true);
        }
        if found(op.flip(), num(a))
            && let Some(s) = self.index_needle(b)
        {
            return (Prefilter::Lit(s), true);
        }
        if op == RelOp::Eq {
            let other = if self.is_record(a) {
                b
            } else if self.is_record(b) {
                a
            } else {
                return UNKNOWN;
            };
            if let Expr::Str(s) = self.ast.expr(self.ast.ungroup(other))
                && is_safe(s, self.utf8)
            {
                return (Prefilter::Lit(s.clone()), false);
            }
        }
        UNKNOWN
    }

    fn condition(&self, e: ExprId, depth: u32) -> Found {
        if depth > 128 {
            return UNKNOWN;
        }
        let e = self.ast.ungroup(e);
        match self.ast.expr(e) {
            Expr::Num(x) if *x == 0.0 => (Prefilter::Never, true),
            Expr::Str(s) if s.is_empty() => (Prefilter::Never, true),
            Expr::Regex(i) => self.regex(*i),
            Expr::Builtin(Func::Index, _) => match self.index_needle(e) {
                Some(s) => (Prefilter::Lit(s), true),
                None => UNKNOWN,
            },
            Expr::Rel(op, a, b) => self.relation(*op, *a, *b),
            Expr::Binary(BinOp::Match, a, b) => {
                match (
                    self.ast.expr(self.ast.ungroup(*a)),
                    self.ast.expr(self.ast.ungroup(*b)),
                ) {
                    (Expr::Field(k), Expr::Regex(i)) => match self.const_field(*k) {
                        Some(0.0) => self.regex(*i),
                        Some(_) => (self.regex(*i).0, false),
                        None => UNKNOWN,
                    },
                    _ => UNKNOWN,
                }
            }
            Expr::Binary(BinOp::And, a, b) => {
                let left = self.condition(*a, depth + 1);
                // An impure operand has to run for every record that reaches it.
                if !self.is_pure(*a) || !self.is_pure(*b) {
                    return (left.0, false);
                }
                meet(left, self.condition(*b, depth + 1))
            }
            Expr::Binary(BinOp::Or, a, b) => {
                if !self.is_pure(*a) || !self.is_pure(*b) {
                    return UNKNOWN;
                }
                join(self.condition(*a, depth + 1), self.condition(*b, depth + 1))
            }
            _ => UNKNOWN,
        }
    }

    fn stmt_changes_record(&self, s: StmtId) -> bool {
        let mut yes = false;
        each_stmt(self.ast, s, &mut |_| {}, &mut |e| {
            yes |= self.changes_record(e);
        });
        yes
    }
}

/// The condition and body of a rule that does nothing unless a condition holds, whether it
/// is written as a pattern or as an `if`. No body prints the record.
pub fn guarded(ast: &Ast, r: &Rule) -> Option<(ExprId, Option<StmtId>)> {
    match r.pat {
        Pattern::Single(e) => return Some((e, r.action)),
        Pattern::Range(..) => return None,
        Pattern::Always => {}
    }
    let mut at = r.action?;
    loop {
        match ast.stmt(at) {
            Stmt::Block(v) if v.len() == 1 => at = v[0],
            Stmt::If(c, then, None) => return Some((*c, Some(*then))),
            _ => return None,
        }
    }
}

/// Finds the prefilter of the main rules. The flag tells that the only rule's condition
/// holds for exactly the records that pass.
pub fn find(ast: &Ast, utf8: bool, posix: bool) -> Found {
    if ast.rules.is_empty() {
        return UNKNOWN;
    }
    let me = Finding::new(ast, utf8, posix);
    let mut all = (Prefilter::Never, true);
    for (i, r) in ast.rules.iter().enumerate() {
        let Some((cond, body)) = guarded(ast, r) else {
            return UNKNOWN;
        };
        let pure = me.is_pure(cond);
        let (p, exact) = me.condition(cond, 0);
        if !pure && p == Prefilter::Any {
            return UNKNOWN;
        }
        all = join(all, (p, exact && pure));
        // Later rules would see a different record from the one that was searched.
        let mutates = !pure || body.is_some_and(|s| me.stmt_changes_record(s));
        if mutates && i + 1 < ast.rules.len() {
            return UNKNOWN;
        }
    }
    let one = ast.rules.len() == 1 && matches!(all.0, Prefilter::Lit(_) | Prefilter::AnyOf(_));
    (all.0, all.1 && one)
}

/// A prefilter ready to search buffers.
pub enum Plan {
    Never,
    Lit(Box<Finder<'static>>),
    All(Vec<Finder<'static>>),
    Packed(Box<Teddy>),
    AnyOf(Vec<Finder<'static>>),
}

impl Plan {
    pub fn new(p: &Prefilter) -> Option<Plan> {
        let own = |s: &Vec<u8>| Finder::new(s).into_owned();
        Some(match p {
            Prefilter::Any => return None,
            Prefilter::Never => Plan::Never,
            Prefilter::Lit(s) => Plan::Lit(Box::new(own(s))),
            Prefilter::All(v) => Plan::All(v.iter().map(own).collect()),
            Prefilter::AnyOf(v) => match Teddy::from_bytes(v, false) {
                Some(t) => Plan::Packed(Box::new(t)),
                None => Plan::AnyOf(v.iter().map(own).collect()),
            },
        })
    }

    /// Whether a hit alone shows that a record passes.
    pub fn hit_is_enough(&self) -> bool {
        !matches!(self, Plan::Never | Plan::All(_))
    }

    /// Position of the first needle in `s`.
    pub fn first_hit(&self, s: &[u8]) -> Option<usize> {
        match self {
            Plan::Never => None,
            Plan::Lit(f) => f.find(s),
            Plan::All(v) => v[0].find(s),
            Plan::Packed(p) => p.find_at(s, 0).map(|m| m.lo),
            Plan::AnyOf(v) => {
                let mut best: Option<usize> = None;
                for f in v {
                    let end = best.map_or(s.len(), |b| (b + f.needle().len()).min(s.len()));
                    best = f.find(&s[..end]).or(best);
                }
                best
            }
        }
    }

    pub fn matches(&self, record: &[u8]) -> bool {
        match self {
            Plan::All(v) => v.iter().all(|f| f.find(record).is_some()),
            p => p.first_hit(record).is_some(),
        }
    }

    /// Like `matches` for a record that contains the needle of `first_hit`.
    pub fn matches_rest(&self, record: &[u8]) -> bool {
        match self {
            Plan::All(v) => v[1..].iter().all(|f| f.find(record).is_some()),
            p => p.matches(record),
        }
    }

    /// Whether no needle contains `sep`, so that a hit lies within one record.
    pub fn fits(p: &Prefilter, sep: u8) -> bool {
        match p {
            Prefilter::Any => false,
            Prefilter::Never => true,
            Prefilter::Lit(s) => !s.contains(&sep),
            Prefilter::All(v) | Prefilter::AnyOf(v) => v.iter().all(|s| !s.contains(&sep)),
        }
    }
}

/// Splits `needles` out of a pattern without operators; see `regex::prefilter`.
pub fn from_literals(mut arms: Vec<Vec<u8>>) -> Found {
    let mut seen: Vec<Vec<u8>> = vec![];
    for a in arms.drain(..) {
        if !seen.contains(&a) {
            seen.push(a);
        }
    }
    match seen.len() {
        1 => (Prefilter::Lit(seen.remove(0)), true),
        2..=MAX_ANY => (Prefilter::AnyOf(seen), true),
        _ => UNKNOWN,
    }
}

/// Runs of literal text that a match must contain, longest first.
pub fn from_runs(mut runs: Vec<Vec<u8>>) -> Prefilter {
    runs.sort_by_key(|r| std::cmp::Reverse(r.len()));
    all_of(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(src: &str) -> Found {
        let (ast, _) = crate::parser::parse(src.as_bytes(), false, true, false)
            .unwrap_or_else(|e| panic!("{src}: {}", e.msg));
        find(&ast, true, false)
    }

    fn lit(s: &str) -> Prefilter {
        Prefilter::Lit(s.into())
    }

    fn some(v: &[&str]) -> Vec<Vec<u8>> {
        v.iter().map(|s| s.as_bytes().to_vec()).collect()
    }

    #[test]
    fn finds_required_text() {
        assert_eq!(of("/abc/"), (lit("abc"), true));
        assert_eq!(of("{ if (/abc/) n++ }"), (lit("abc"), true));
        assert_eq!(of("$2 ~ /abc/"), (lit("abc"), false));
        assert_eq!(of("/^abc$/"), (lit("abc"), false));
        assert_eq!(of("index($0, \"x\") > 0"), (lit("x"), true));
        assert_eq!(of("0 < index($0, \"x\")"), (lit("x"), true));
        assert_eq!(of("$0 == \"xy\""), (lit("xy"), false));
        assert_eq!(of("/ab|cd/"), (Prefilter::AnyOf(some(&["ab", "cd"])), true));
        assert_eq!(
            of("/ab/ || /cd/"),
            (Prefilter::AnyOf(some(&["ab", "cd"])), true)
        );
        assert_eq!(
            of("/ab/ && /cd/"),
            (Prefilter::All(some(&["ab", "cd"])), false)
        );
        assert_eq!(
            of("/ab/ { n++ } /cd/ { m++ }"),
            (Prefilter::AnyOf(some(&["ab", "cd"])), false)
        );
        assert_eq!(
            of("/id=[0-9]+ code/"),
            (Prefilter::All(some(&[" code", "id="])), false)
        );
        assert_eq!(of("/abx?c[de]f/").0, lit("ab"));
        assert_eq!(
            of("/ab.*x|cd[0-9]/"),
            (Prefilter::AnyOf(some(&["x", "cd"])), false)
        );
        assert_eq!(of("0").0, Prefilter::Never);
    }

    #[test]
    fn gives_up_when_every_record_matters() {
        for src in [
            "/ab/, /cd/",
            "!/ab/",
            "/ab/ { $1 = 2 } /cd/",
            "/ab/ { f() } /cd/; function f() { $0 = 3 }",
            "f() || /ab/; function f() { return n++ }",
            "/ab/ || a[$1]",
            "/ab/ || 1 / $1",
            "{ if (/ab/) n++; else m++ }",
            "{ n++ }",
            "/a*b*/",
            "/(ab)?/",
            "match($0, /ab/)",
        ] {
            assert_eq!(of(src).0, Prefilter::Any, "{src}");
        }
        // The right side runs only for records that contain the left side's text.
        assert_eq!(of("/ab/ && n++"), (lit("ab"), false));
        // Harmless functions do not matter.
        assert_ne!(
            of("/ab/ { n = f(n) } /cd/; function f(x) { x += 2; return x }").0,
            Prefilter::Any
        );
    }

    #[test]
    fn plans_agree_with_plain_search() {
        let sets = [
            Prefilter::Lit(b"ab".to_vec()),
            Prefilter::AnyOf(some(&["ab", "b", "xyz"])),
            Prefilter::AnyOf(some(&["ab", "cda", "xyz", "zz"])),
        ];
        let mut s = 99u64;
        for p in &sets {
            let plan = Plan::new(p).unwrap();
            let needles = match p {
                Prefilter::Lit(s) => vec![s.clone()],
                Prefilter::All(v) | Prefilter::AnyOf(v) => v.clone(),
                _ => vec![],
            };
            for round in 0..2000 {
                let text: Vec<u8> = (0..round % 90)
                    .map(|_| {
                        s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                        b"abcdxyz-"[(s >> 40) as usize % 8]
                    })
                    .collect();
                let want = needles
                    .iter()
                    .filter_map(|n| Finder::new(n).find(&text))
                    .min();
                assert_eq!(plan.first_hit(&text), want);
                assert_eq!(plan.matches(&text), want.is_some());
            }
        }
    }
}
