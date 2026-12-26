//! Optimization passes over bytecode with virtual registers, then register assignment.
//!
//! In order: small functions are inlined; constants are folded, copies and repeated
//! arithmetic are replaced, and code without effect is dropped; work that does not change
//! inside a loop moves in front of it; `sprintf` that is only printed becomes `printf`;
//! loops that only compute with numbers get a form that runs without the interpreter
//! (`num_loop`); finally registers are shared between values that are not needed at the
//! same time.

mod item_loop;
mod num_loop;

use hashbrown::{HashMap, HashSet};

use crate::ast::{ArithOp, Redir, RelOp, Special};
use crate::code::*;
use crate::num;
use crate::symbols::Kind;

#[cfg(test)]
#[path = "tests/opt.rs"]
mod ported;

const INLINE_MAX_OPS: usize = 32;
const INLINE_CALLER_OPS: usize = 1024;
const INLINE_ROUNDS: usize = 2;
const FOLD_ROUNDS: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Begin,
    Main,
    End,
    Func,
}

/// The code of one section or function before registers are assigned.
#[derive(Clone)]
pub struct Unit {
    pub code: Vec<Op>,
    pub params: usize,
    pub values: usize,
    pub nums: usize,
    /// Kinds of the parameters of a function.
    pub kinds: Vec<Kind>,
}

impl Unit {
    fn ops(&self) -> usize {
        let is_op = |op: &&Op| !matches!(op, Op::Label { .. });
        self.code.iter().filter(is_op).count()
    }
}

struct Opt {
    p: Program,
    labels: u32,
    /// Where the only rule continues after its condition; not a jump target.
    body: Option<u32>,
    num_consts: HashMap<u64, Opd>,
    /// Functions that can change the record, special variables or fields.
    clobbers: Vec<bool>,
}

/// Optimizes the units and assembles the program.
pub fn finish(p: Program, units: Vec<(Role, Unit)>, labels: u32, body: Option<u32>) -> Program {
    let num_consts = p.consts.iter().enumerate().filter_map(|(i, c)| match c {
        Const::Num(x) => Some((x.to_bits(), Opd::new(Tag::Const, i as u32))),
        _ => None,
    });
    let mut o = Opt {
        num_consts: num_consts.collect(),
        p,
        labels,
        body,
        clobbers: vec![],
    };
    let (roles, mut units): (Vec<_>, Vec<_>) = units.into_iter().unzip();
    let first = roles
        .iter()
        .position(|r| *r == Role::Func)
        .unwrap_or(roles.len());
    o.inline(&mut units, first);
    for _ in 0..FOLD_ROUNDS {
        let reads = o.global_reads(&mut units);
        let mut changed = false;
        for u in &mut units {
            changed |= o.fold(u, &reads);
        }
        if !changed {
            break;
        }
    }
    o.find_clobbers(&mut units[first..]);
    for u in &mut units {
        o.hoist(u);
    }
    let reads = o.global_reads(&mut units);
    for u in &mut units {
        o.fuse_sprintf(u, &reads);
        o.num_loops(u);
        o.item_loops(u);
    }
    o.assemble(&roles, units)
}

fn vreg(i: u32) -> Opd {
    Opd::new(Tag::V, i)
}

fn freg(i: u32) -> Opd {
    Opd::new(Tag::F, i)
}

/// Whether an instruction never continues with the next one.
fn leaves(op: &Op) -> bool {
    matches!(
        op,
        Op::Jmp { .. }
            | Op::Return { .. }
            | Op::Next
            | Op::NextFile
            | Op::Exit { .. }
            | Op::ExitSame
            | Op::End
    )
}

/// Position of each label.
fn label_positions(code: &[Op]) -> HashMap<u32, usize> {
    let labels = code.iter().enumerate();
    labels
        .filter_map(|(i, op)| match op {
            Op::Label { t } => Some((*t, i)),
            _ => None,
        })
        .collect()
}

/// A loop as a range of instructions, from its label to its last jump back.
#[derive(Clone, Copy, Debug)]
struct Span {
    label: u32,
    from: usize,
    to: usize,
}

/// Loops from the shortest to the longest.
fn loops(code: &mut [Op]) -> Vec<Span> {
    let at = label_positions(code);
    let mut found: HashMap<u32, Span> = HashMap::new();
    for (i, op) in code.iter_mut().enumerate() {
        if let Some(t) = op.target()
            && at[t] <= i
        {
            let (label, from) = (*t, at[t]);
            found.insert(label, Span { label, from, to: i });
        }
    }
    let mut v: Vec<_> = found.into_values().collect();
    v.sort_by_key(|s| (s.to - s.from, s.from));
    v
}

/// How often each register is defined and used in a unit.
#[derive(Default)]
struct Counts {
    f_defs: Vec<u32>,
    f_uses: Vec<u32>,
    v_uses: Vec<u32>,
}

impl Opt {
    fn label(&mut self) -> u32 {
        self.labels += 1;
        self.labels - 1
    }

    fn constant(&mut self, x: f64) -> Opd {
        if let Some(o) = self.num_consts.get(&x.to_bits()) {
            return *o;
        }
        self.p.consts.push(Const::Num(x));
        let o = Opd::new(Tag::Const, self.p.consts.len() as u32 - 1);
        self.num_consts.insert(x.to_bits(), o);
        o
    }

    fn uninit(&mut self) -> Opd {
        let known = self.p.consts.iter().position(|c| *c == Const::Uninit);
        let i = known.unwrap_or_else(|| {
            self.p.consts.push(Const::Uninit);
            self.p.consts.len() - 1
        });
        Opd::new(Tag::Const, i as u32)
    }

    fn num(&self, o: Opd) -> Option<f64> {
        match o.tag() {
            Tag::Const => match self.p.consts[o.index()] {
                Const::Num(x) => Some(x),
                _ => None,
            },
            _ => None,
        }
    }

    // ---- Inlining ----

    fn inline(&mut self, units: &mut [Unit], first: usize) {
        let recursive = self.recursive(&units[first..]);
        for i in 0..units.len() {
            for _ in 0..INLINE_ROUNDS {
                let mut ops = units[i].ops();
                let mut u = units[i].clone();
                let mut out = vec![];
                let mut changed = false;
                for op in std::mem::take(&mut u.code) {
                    if let Op::Call { d, meta } = op {
                        let f = self.p.calls[meta as usize].func as usize;
                        let callee = &units[first + f];
                        let n = callee.ops();
                        let fits = n <= INLINE_MAX_OPS && ops + n <= INLINE_CALLER_OPS;
                        if !recursive[f]
                            && first + f != i
                            && fits
                            && self.call_body(callee, d, meta, &mut u, &mut out)
                        {
                            ops += n;
                            changed = true;
                            continue;
                        }
                    }
                    out.push(op);
                }
                if !changed {
                    break;
                }
                u.code = out;
                units[i] = u;
            }
        }
    }

    /// Functions that can reach themselves.
    fn recursive(&self, funcs: &[Unit]) -> Vec<bool> {
        let calls: Vec<Vec<usize>> = funcs
            .iter()
            .map(|u| {
                let ops = u.code.iter();
                ops.filter_map(|op| match op {
                    Op::Call { meta, .. } => Some(self.p.calls[*meta as usize].func as usize),
                    _ => None,
                })
                .collect()
            })
            .collect();
        (0..funcs.len())
            .map(|f| {
                let mut seen = HashSet::new();
                let mut stack = calls[f].clone();
                while let Some(g) = stack.pop() {
                    if g == f {
                        return true;
                    }
                    if seen.insert(g) {
                        stack.extend(&calls[g]);
                    }
                }
                false
            })
            .collect()
    }

    /// Appends the body of a call. Returns false, having changed nothing, when a parameter
    /// needs a frame.
    fn call_body(
        &mut self,
        callee: &Unit,
        d: u32,
        meta: u32,
        u: &mut Unit,
        out: &mut Vec<Op>,
    ) -> bool {
        let args = self.p.calls[meta as usize].args.clone();
        for (i, k) in callee.kinds.iter().enumerate() {
            let ok = match args.get(i) {
                Some(Arg::Val(_)) => !matches!(k, Kind::Array | Kind::Open),
                Some(Arg::Arr(_)) => *k == Kind::Array,
                Some(Arg::Unused) | None => *k == Kind::Scalar,
                Some(Arg::Open(..)) => false,
            };
            if !ok {
                return false;
            }
        }
        let (v0, f0) = (u.values as u32, u.nums as u32);
        u.values += callee.values;
        u.nums += callee.nums;
        for i in 0..callee.params {
            let a = match args.get(i) {
                Some(Arg::Val(o)) => *o,
                Some(Arg::Arr(_) | Arg::Open(..)) => continue,
                _ => self.uninit(),
            };
            let to = vreg(v0 + i as u32);
            out.push(Op::Set { to, a });
        }
        let mut names: HashMap<u32, u32> = HashMap::new();
        let done = self.label();
        let last = callee.code.len();
        for (i, op) in callee.code.iter().enumerate() {
            let mut op = op.duplicate(&mut self.p);
            let shift = |o: &mut Opd| match o.tag() {
                Tag::V => *o = vreg(o.index() as u32 + v0),
                Tag::F | Tag::FieldAt => *o = Opd::new(o.tag(), o.index() as u32 + f0),
                _ => {}
            };
            op.uses(&mut self.p, &mut |x| match x {
                Use::Read(o) | Use::Write(o) | Use::Update(o) => shift(o),
                Use::DefF(r) => *r += f0,
                Use::DefV(r) | Use::Take(r) => *r += v0,
            });
            op.arrays(&mut self.p, &mut |a| {
                if let Err(slot) = a.split()
                    && let Some(Arg::Arr(b)) = args.get(slot)
                {
                    *a = *b;
                }
            });
            if let Op::Label { t } = &mut op {
                *t = *names.entry(*t).or_insert_with(|| self.label());
            } else if let Some(t) = op.target() {
                *t = *names.entry(*t).or_insert_with(|| self.label());
            }
            match op {
                Op::End => {}
                Op::Return { a } => {
                    let a = if a == Opd::NONE { self.uninit() } else { a };
                    out.push(Op::Set { to: vreg(d), a });
                    // The last instructions are a final return and `End`.
                    if i + 2 < last {
                        out.push(Op::Jmp { t: done });
                    }
                }
                op => out.push(op),
            }
        }
        out.push(Op::Label { t: done });
        true
    }

    // ---- Folding ----

    /// How often each global is read anywhere.
    fn global_reads(&mut self, units: &mut [Unit]) -> Vec<u32> {
        let mut n = vec![0; self.p.globals.len()];
        for op in units.iter_mut().flat_map(|u| &mut u.code) {
            op.uses(&mut self.p, &mut |x| {
                if let Use::Read(o) | Use::Update(o) = x
                    && o.tag() == Tag::Global
                {
                    n[o.index()] += 1;
                }
            });
        }
        n
    }

    fn counts(&mut self, u: &mut Unit) -> Counts {
        let mut c = Counts {
            f_defs: vec![0; u.nums],
            f_uses: vec![0; u.nums],
            v_uses: vec![0; u.values],
        };
        for op in &mut u.code {
            op.uses(&mut self.p, &mut |x| match x {
                Use::Read(o) | Use::Update(o) => match o.tag() {
                    Tag::F | Tag::FieldAt => c.f_uses[o.index()] += 1,
                    Tag::V => c.v_uses[o.index()] += 1,
                    _ => {}
                },
                Use::Take(r) => c.v_uses[*r as usize] += 1,
                Use::DefF(r) => c.f_defs[*r as usize] += 1,
                Use::Write(_) | Use::DefV(_) => {}
            });
        }
        c
    }

    fn fold(&mut self, u: &mut Unit, reads: &[u32]) -> bool {
        let mut changed = self.fold_blocks(u);
        changed |= self.fuse_updates(u);
        changed |= self.drop_dead(u, reads);
        changed
    }

    /// Replaces operands and instructions by simpler ones, one block at a time.
    fn fold_blocks(&mut self, u: &mut Unit) -> bool {
        let mut b = Block::default();
        let mut changed = false;
        let mut dead = false;
        let mut out = Vec::with_capacity(u.code.len());
        for mut op in std::mem::take(&mut u.code) {
            if let Op::Label { .. } = op {
                dead = false;
                b = Block::default();
                out.push(op);
                continue;
            }
            if dead && !matches!(op, Op::End) {
                changed = true;
                continue;
            }
            changed |= b.replace(&mut op, &mut self.p);
            if let Some(new) = self.simplify(op) {
                op = new;
                changed = true;
            }
            if let Op::Jmp { t: NEVER } = op {
                changed = true;
                continue;
            }
            if let Some(d) = b.known(&op) {
                op = Op::ToNum {
                    d: match op {
                        Op::Arith { d, .. } | Op::Neg { d, .. } | Op::Cmp { d, .. } => d,
                        _ => unreachable!("only these are remembered"),
                    },
                    a: freg(d),
                };
                changed = true;
            }
            b.record(&mut op, &mut self.p);
            dead = leaves(&op);
            out.push(op);
        }
        u.code = out;
        changed
    }

    /// A simpler instruction with the same effect. A jump that is never taken becomes a
    /// jump to `NEVER`.
    fn simplify(&mut self, op: Op) -> Option<Op> {
        let branch = |yes: bool, t| Op::Jmp {
            t: if yes { t } else { NEVER },
        };
        let set = |me: &mut Self, d, x| {
            let a = me.constant(x);
            Some(Op::ToNum { d, a })
        };
        let flag = |b: bool| f64::from(u8::from(b));
        match op {
            Op::Arith { op, d, a, b } => match (self.num(a), self.num(b)) {
                (Some(x), Some(y)) => {
                    let r = match op {
                        ArithOp::Add => x + y,
                        ArithOp::Sub => x - y,
                        ArithOp::Mul => x * y,
                        ArithOp::Div if y != 0.0 => x / y,
                        ArithOp::Mod if y != 0.0 => num::rem(x, y),
                        _ => return None,
                    };
                    set(self, d, r)
                }
                // Constants go to the right.
                (Some(_), None) if matches!(op, ArithOp::Add | ArithOp::Mul) => {
                    Some(Op::Arith { op, d, a: b, b: a })
                }
                _ => None,
            },
            Op::Neg { d, a } => {
                let x = self.num(a)?;
                set(self, d, -x)
            }
            Op::Not { d, a } => {
                let x = self.num(a)?;
                set(self, d, flag(x == 0.0))
            }
            Op::Cmp { op, d, a, b } => match (self.num(a), self.num(b)) {
                (Some(x), Some(y)) => set(self, d, flag(rel(op, x, y))),
                _ if matches!(op, RelOp::Gt | RelOp::Ge) => Some(Op::Cmp {
                    op: op.flip(),
                    d,
                    a: b,
                    b: a,
                }),
                _ => None,
            },
            Op::JCmp { op, want, a, b, t } => match (self.num(a), self.num(b)) {
                (Some(x), Some(y)) => Some(branch(rel(op, x, y) == want, t)),
                _ if matches!(op, RelOp::Gt | RelOp::Ge) => Some(Op::JCmp {
                    op: op.flip(),
                    want,
                    a: b,
                    b: a,
                    t,
                }),
                _ => None,
            },
            Op::Set { to, a } if to == a => Some(Op::Jmp { t: NEVER }),
            Op::JTrue { want, a, t } => match a.tag() {
                Tag::Const => {
                    let truth = match &self.p.consts[a.index()] {
                        Const::Uninit => false,
                        Const::Num(x) => *x != 0.0,
                        Const::Str(s) => !s.is_empty(),
                    };
                    Some(branch(truth == want, t))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// `x = x + y` becomes `x += y`.
    fn fuse_updates(&mut self, u: &mut Unit) -> bool {
        let c = self.counts(u);
        let mut changed = false;
        for i in 1..u.code.len() {
            let (
                Op::Arith { op, d, a, b },
                Op::Set {
                    to,
                    a: from @ Opd(_),
                },
            ) = (u.code[i - 1], u.code[i])
            else {
                continue;
            };
            if from != freg(d) || c.f_uses[d as usize] != 1 || c.f_defs[d as usize] != 1 {
                continue;
            }
            let b = if a == to {
                b
            } else if b == to && matches!(op, ArithOp::Add | ArithOp::Mul) {
                a
            } else {
                continue;
            };
            u.code[i - 1] = Op::Aug { op, to, b, d: NONE };
            u.code[i] = Op::Label { t: NEVER };
            changed = true;
        }
        u.code.retain(|op| !matches!(op, Op::Label { t: NEVER }));
        changed
    }

    /// Drops results that nobody reads, stores to globals that nobody reads, labels that
    /// nobody jumps to, and jumps to the next instruction.
    fn drop_dead(&mut self, u: &mut Unit, reads: &[u32]) -> bool {
        let c = self.counts(u);
        let mut targets = HashSet::new();
        targets.extend(self.body);
        for op in &mut u.code {
            targets.extend(op.target().map(|t| *t));
        }
        let before = u.code.len();
        let next: Vec<Option<Op>> = (1..=before).map(|i| u.code.get(i).copied()).collect();
        let mut i = 0;
        u.code.retain(|op| {
            i += 1;
            let unread = |d: u32| c.f_uses[d as usize] == 0;
            match *op {
                Op::Label { t } => targets.contains(&t),
                Op::Jmp { t } => !matches!(next[i - 1], Some(Op::Label { t: n }) if n == t),
                Op::Arith { op, d, .. } => {
                    !(unread(d) && matches!(op, ArithOp::Add | ArithOp::Sub | ArithOp::Mul))
                }
                Op::Neg { d, .. }
                | Op::ToNum { d, .. }
                | Op::Not { d, .. }
                | Op::Cmp { d, .. }
                | Op::In { d, .. }
                | Op::Count { d, .. }
                | Op::SpecialNum { d, .. } => !unread(d),
                Op::Special { d, .. } => c.v_uses[d as usize] > 0,
                Op::Set { to, .. } | Op::Move { to, .. } => match to.tag() {
                    Tag::V => c.v_uses[to.index()] > 0,
                    _ => reads[to.index()] > 0,
                },
                _ => true,
            }
        });
        // A result that is only stored elsewhere.
        for op in &mut u.code {
            if let Op::Aug { d, .. }
            | Op::Incr { d, .. }
            | Op::IncrField { d, .. }
            | Op::IncrElem { d, .. } = op
                && *d != NONE
                && c.f_uses[*d as usize] == 0
            {
                *d = NONE;
            }
        }
        u.code.len() != before
    }

    // ---- Loop-invariant code ----

    /// Finds the functions after which `NF` may differ.
    fn find_clobbers(&mut self, funcs: &mut [Unit]) {
        self.clobbers = vec![false; funcs.len()];
        loop {
            let old = self.clobbers.clone();
            for (i, u) in funcs.iter().enumerate() {
                self.clobbers[i] |= u.code.iter().any(|op| self.changes_record(op));
            }
            if old == self.clobbers {
                return;
            }
        }
    }

    fn changes_record(&self, op: &Op) -> bool {
        match op {
            Op::SetField { .. }
            | Op::IncrField { .. }
            | Op::SetSpecial { .. }
            | Op::Getline { .. } => true,
            Op::Sub { meta, .. } => matches!(
                self.p.subs[*meta as usize].target,
                Place::Field(_) | Place::Special(Special::Nf)
            ),
            Op::Call { meta, .. } => self.clobbers[self.p.calls[*meta as usize].func as usize],
            _ => false,
        }
    }

    /// Moves arithmetic on unchanged registers, and reading `NF`, in front of loops.
    fn hoist(&mut self, u: &mut Unit) {
        let mut done = HashSet::new();
        while let Some(s) = loops(&mut u.code)
            .into_iter()
            .find(|s| !done.contains(&s.label))
        {
            done.insert(s.label);
            if !single_entry(&mut u.code, s) || num_loop::is_numeric(&u.code[s.from..=s.to]) {
                continue;
            }
            let clobbered = u.code[s.from..=s.to]
                .iter()
                .any(|op| self.changes_record(op));
            // Registers defined in the loop, and how often anywhere.
            let mut f_defs = vec![0; u.nums];
            let mut v_defs = vec![0; u.values];
            let mut inside = vec![false; u.nums];
            for (i, op) in u.code.iter_mut().enumerate() {
                op.uses(&mut self.p, &mut |x| match x {
                    Use::DefF(d) => {
                        f_defs[*d as usize] += 1;
                        inside[*d as usize] |= (s.from..=s.to).contains(&i);
                    }
                    Use::DefV(d) => v_defs[*d as usize] += 1,
                    Use::Write(o) | Use::Update(o) if o.tag() == Tag::V => v_defs[o.index()] += 1,
                    _ => {}
                });
            }
            let mut moved = vec![];
            let mut kept = vec![];
            let mut values = vec![];
            for mut op in u.code.drain(s.from..=s.to) {
                // A value now used in every round cannot be moved out of its register.
                if let Op::Move { to, from } = op
                    && values.contains(&from)
                {
                    op = Op::Set { to, a: vreg(from) };
                }
                let fixed = |o: Opd| match o.tag() {
                    Tag::F => !inside[o.index()],
                    Tag::Const => true,
                    _ => false,
                };
                let hoisted = match op {
                    Op::Special { sv: Special::Nf, d } => !clobbered && v_defs[d as usize] == 1,
                    Op::SpecialNum { sv: Special::Nf, d } => !clobbered && f_defs[d as usize] == 1,
                    Op::Arith {
                        op: ArithOp::Add | ArithOp::Sub | ArithOp::Mul,
                        d,
                        a,
                        b,
                    } => f_defs[d as usize] == 1 && fixed(a) && fixed(b),
                    Op::Neg { d, a } | Op::ToNum { d, a } => f_defs[d as usize] == 1 && fixed(a),
                    _ => false,
                };
                if hoisted {
                    if let Op::Special { d, .. } = op {
                        values.push(d);
                    } else if let Op::Arith { d, .. }
                    | Op::Neg { d, .. }
                    | Op::ToNum { d, .. }
                    | Op::SpecialNum { d, .. } = op
                    {
                        inside[d as usize] = false;
                    }
                    moved.push(op);
                } else {
                    kept.push(op);
                }
            }
            moved.extend(kept);
            u.code.splice(s.from..s.from, moved);
        }
    }

    // ---- Printing `sprintf` ----

    /// `print sprintf(...)`, also through a variable that nothing else reads.
    fn fuse_sprintf(&mut self, u: &mut Unit, reads: &[u32]) {
        let c = self.counts(u);
        let only_arg = |me: &Self, op: &Op| match *op {
            Op::Print {
                redir,
                at,
                n: 1,
                target,
            } => Some((redir, me.p.args[at as usize], target)),
            _ => None,
        };
        for i in 0..u.code.len() {
            let Op::Sprintf { d, at, n } = u.code[i] else {
                continue;
            };
            if c.v_uses[d as usize] != 1 {
                continue;
            }
            let (via, print) = match u.code[i + 1] {
                Op::Move { to, from }
                    if from == d
                        && match to.tag() {
                            Tag::V => c.v_uses[to.index()] == 1,
                            _ => reads[to.index()] == 1,
                        } =>
                {
                    (to, i + 2)
                }
                _ => (vreg(d), i + 1),
            };
            let Some((redir, arg, target)) = only_arg(self, &u.code[print]) else {
                continue;
            };
            if arg != via || (redir != Redir::None && target == via) {
                continue;
            }
            u.code[i..=print].fill(Op::Label { t: NEVER });
            u.code[print] = Op::Printf {
                redir,
                ln: true,
                at,
                n,
                target,
            };
        }
        u.code.retain(|op| !matches!(op, Op::Label { t: NEVER }));
    }

    // ---- Registers and layout ----

    /// Gives registers whose values are never needed at the same time the same number.
    fn assign_registers(&mut self, u: &mut Unit) {
        let mut v = Lives::new(u.values);
        let mut f = Lives::new(u.nums);
        for (i, op) in u.code.iter_mut().enumerate() {
            op.uses(&mut self.p, &mut |x| match x {
                Use::Read(o) | Use::Write(o) | Use::Update(o) => match o.tag() {
                    Tag::V => v.touch(o.index(), i),
                    Tag::F | Tag::FieldAt => f.touch(o.index(), i),
                    _ => {}
                },
                Use::DefF(r) => f.touch(*r as usize, i),
                Use::DefV(r) | Use::Take(r) => v.touch(*r as usize, i),
            });
        }
        let at = label_positions(&u.code);
        for (i, op) in u.code.iter_mut().enumerate() {
            if let Some(t) = op.target()
                && at[t] < i
            {
                v.extend(at[t], i);
                f.extend(at[t], i);
            }
        }
        let (v, values) = v.share(u.params);
        let (f, nums) = f.share(0);
        let place = |o: &mut Opd| match o.tag() {
            Tag::V => *o = vreg(v[o.index()]),
            Tag::F | Tag::FieldAt => *o = Opd::new(o.tag(), f[o.index()]),
            _ => {}
        };
        for op in &mut u.code {
            op.uses(&mut self.p, &mut |x| match x {
                Use::Read(o) | Use::Write(o) | Use::Update(o) => place(o),
                Use::DefF(r) => *r = f[*r as usize],
                Use::DefV(r) | Use::Take(r) => *r = v[*r as usize],
            });
            if let Op::NumLoop { id } = op {
                let l = &mut self.p.loops[*id as usize];
                l.loads
                    .iter_mut()
                    .chain(&mut l.stores)
                    .for_each(|s| place(&mut s.1));
            }
            if let Op::ItemLoop { id } = op {
                place(&mut self.p.items[*id as usize].limit);
            }
        }
        (u.values, u.nums) = (values, nums);
    }

    fn assemble(mut self, roles: &[Role], units: Vec<Unit>) -> Program {
        let mut at: HashMap<u32, u32> = HashMap::new();
        for (role, mut u) in roles.iter().zip(units) {
            self.assign_registers(&mut u);
            let entry = self.p.code.len();
            for op in u.code {
                match op {
                    Op::Label { t } => {
                        at.insert(t, self.p.code.len() as u32);
                    }
                    op => self.p.code.push(op),
                }
            }
            let s = Section {
                entry,
                end: self.p.code.len() - 1,
                values: u.values,
                nums: u.nums,
                params: u.params,
                has_arrays: u.kinds.contains(&Kind::Array) || u.kinds.contains(&Kind::Open),
            };
            match role {
                Role::Begin => self.p.begin = Some(s),
                Role::Main => self.p.main = Some(s),
                Role::End => self.p.end = Some(s),
                Role::Func => self.p.funcs.push(s),
            }
        }
        for op in &mut self.p.code {
            if let Some(t) = op.target() {
                *t = at[t];
            }
        }
        for e in self.p.loops.iter_mut().flat_map(|l| &mut l.exits) {
            *e = at[e];
        }
        for l in &mut self.p.items {
            l.exit = at[&l.exit];
        }
        self.p.exact_body = self.body.map(|l| at[&l] as usize);
        self.p
    }
}

/// No label; marks what is to be removed.
const NEVER: u32 = u32::MAX;

fn rel(op: RelOp, x: f64, y: f64) -> bool {
    match op {
        RelOp::Eq => x == y,
        RelOp::Ne => x != y,
        RelOp::Lt => x < y,
        RelOp::Le => x <= y,
        RelOp::Gt => x > y,
        RelOp::Ge => x >= y,
    }
}

/// Whether nothing jumps into a loop from outside.
fn single_entry(code: &mut [Op], s: Span) -> bool {
    let inside: HashSet<u32> = code[s.from..=s.to]
        .iter()
        .filter_map(|op| match op {
            Op::Label { t } => Some(*t),
            _ => None,
        })
        .collect();
    code.iter_mut().enumerate().all(|(i, op)| {
        (s.from..=s.to).contains(&i) || op.target().is_none_or(|t| !inside.contains(t))
    })
}

/// What is known within one block.
#[derive(Default)]
struct Block {
    /// Registers that hold the same value as another operand.
    copies: Vec<(Opd, Opd)>,
    /// Arithmetic whose result is still in a register.
    results: Vec<(Op, u32)>,
}

impl Block {
    const MAX_RESULTS: usize = 128;

    fn copy_of(&self, o: Opd) -> Option<Opd> {
        self.copies.iter().find(|c| c.0 == o).map(|c| c.1)
    }

    fn replace(&self, op: &mut Op, p: &mut Program) -> bool {
        let mut changed = false;
        // The arguments of an append are read while the variable grows.
        let growing = match op {
            Op::Append { to, .. } => Some(*to),
            _ => None,
        };
        if let Op::Move { to, from } = *op
            && let Some(a) = self.copy_of(vreg(from))
        {
            *op = Op::Set { to, a };
            changed = true;
        }
        op.uses(p, &mut |x| {
            if let Use::Read(o) = x
                && matches!(o.tag(), Tag::V | Tag::F)
                && let Some(a) = self.copy_of(*o)
                && Some(a) != growing
            {
                *o = a;
                changed = true;
            }
        });
        changed
    }

    /// The operation without its result, if it is one worth remembering.
    fn key(op: &Op) -> Option<(Op, u32)> {
        let mut k = *op;
        let r = match &mut k {
            Op::Arith {
                op: ArithOp::Add | ArithOp::Sub | ArithOp::Mul,
                d,
                a,
                b,
            }
            | Op::Cmp { d, a, b, .. } => (d, [*a, *b]),
            Op::Neg { d, a } => (d, [*a, *a]),
            _ => return None,
        };
        let plain = |o: &Opd| matches!(o.tag(), Tag::V | Tag::F | Tag::Global | Tag::Const);
        if !r.1.iter().all(plain) {
            return None;
        }
        let d = std::mem::replace(r.0, 0);
        Some((k, d))
    }

    /// The register that already holds the result of `op`.
    fn known(&self, op: &Op) -> Option<u32> {
        let (k, _) = Self::key(op)?;
        self.results.iter().find(|r| r.0 == k).map(|r| r.1)
    }

    fn forget(&mut self, o: Opd) {
        self.copies.retain(|c| c.0 != o && c.1 != o);
        self.results.retain(|(k, d)| {
            let reads = match k {
                Op::Arith { a, b, .. } | Op::Cmp { a, b, .. } => *a == o || *b == o,
                Op::Neg { a, .. } => *a == o,
                _ => false,
            };
            !reads && freg(*d) != o
        });
    }

    /// Notes the effect of `op`, which follows everything noted before.
    fn record(&mut self, op: &mut Op, p: &mut Program) {
        // Calls can assign any global, and so can `var=value` operands met by `getline`.
        if matches!(op, Op::Call { .. } | Op::Getline { .. }) {
            let is_global = |o: &Opd| o.tag() == Tag::Global;
            self.copies.retain(|c| !is_global(&c.0) && !is_global(&c.1));
            self.results.retain(|(k, _)| match k {
                Op::Arith { a, b, .. } | Op::Cmp { a, b, .. } => !is_global(a) && !is_global(b),
                Op::Neg { a, .. } => !is_global(a),
                _ => false,
            });
        }
        let mut changed = vec![];
        op.uses(p, &mut |x| match x {
            Use::Write(o) | Use::Update(o) => changed.push(*o),
            Use::DefF(d) => changed.push(freg(*d)),
            Use::DefV(d) | Use::Take(d) => changed.push(vreg(*d)),
            Use::Read(_) => {}
        });
        for o in &changed {
            self.forget(*o);
        }
        let is_num = |o: Opd| match o.tag() {
            Tag::F => true,
            Tag::Const => matches!(p.consts[o.index()], Const::Num(_)),
            _ => false,
        };
        match *op {
            Op::ToNum { d, a } if is_num(a) && a != freg(d) => self.copies.push((freg(d), a)),
            Op::Set { to, a }
                if to.tag() == Tag::V
                    && a != to
                    && matches!(a.tag(), Tag::V | Tag::F | Tag::Global | Tag::Const) =>
            {
                self.copies.push((to, a));
            }
            _ => {}
        }
        if self.results.len() < Self::MAX_RESULTS
            && let Some((k, d)) = Self::key(op)
        {
            let reads_itself = match k {
                Op::Arith { a, b, .. } | Op::Cmp { a, b, .. } => a == freg(d) || b == freg(d),
                Op::Neg { a, .. } => a == freg(d),
                _ => false,
            };
            if !reads_itself {
                self.results.push((k, d));
            }
        }
    }
}

/// First and last use of each register.
struct Lives(Vec<Option<(usize, usize)>>);

impl Lives {
    fn new(n: usize) -> Lives {
        Lives(vec![None; n])
    }

    fn touch(&mut self, r: usize, at: usize) {
        self.0[r] = Some((self.0[r].map_or(at, |l| l.0), at));
    }

    /// A value from before a loop that is used in it stays until its end.
    fn extend(&mut self, from: usize, to: usize) {
        for (first, last) in self.0.iter_mut().flatten() {
            if *first < from && (from..to).contains(last) {
                *last = to;
            }
        }
    }

    /// New numbers, keeping the first `fixed` ones, and how many there are.
    fn share(&self, fixed: usize) -> (Vec<u32>, usize) {
        let mut order: Vec<_> = (fixed..self.0.len())
            .filter_map(|r| self.0[r].map(|l| (l, r)))
            .collect();
        order.sort_unstable();
        let mut to: Vec<u32> = (0..self.0.len() as u32).collect();
        // Registers by the end of their last value, and free ones.
        let mut busy = std::collections::BinaryHeap::new();
        let mut free: Vec<u32> = vec![];
        let mut n = fixed as u32;
        for ((first, last), r) in order {
            while let Some(std::cmp::Reverse((end, x))) = busy.peek().copied()
                && end < first
            {
                busy.pop();
                free.push(x);
            }
            let x = free.pop().unwrap_or_else(|| {
                n += 1;
                n - 1
            });
            to[r] = x;
            busy.push(std::cmp::Reverse((last, x)));
        }
        (to, n as usize)
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::*;

    #[test]
    fn a_hoisted_value_lasts_for_every_round() {
        let src = "{ for (i = 0; i < 3; i++) print (1 ? NF : x) }";
        let (_, out, _) = vt_run_balanced(src, "a b\n", false, false);
        assert_eq!(out, "2\n2\n2\n");
    }

    #[test]
    fn numeric_loops_hoist_only_what_cannot_fail() {
        let src = "BEGIN { z = 0; k = 6
            for (i = 0; i < 3; i++) { t = k / 4 * i; if (i > 5) q = 1 / z; s += t; u = t }
            print s, t, u, q \"\" }";
        let (code, out, _) = vt_run_balanced(src, "", false, false);
        assert_eq!((code, &out[..]), (0, "4.5 3 3 \n"));
    }
}
