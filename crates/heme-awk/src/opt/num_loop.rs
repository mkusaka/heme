//! Loops that only compute with numbers.
//!
//! The instructions of such a loop are rewritten for a small register file: variables and
//! registers become slots, constants too. Copies are removed, jumps are shortened, and the
//! result is accepted when at most 32 slots remain. The original code stays behind it and
//! runs whenever a variable does not hold a number.

use hashbrown::HashMap;

use super::{Opt, Span, Unit, loops, single_entry};
use crate::ast::{ArithOp, Incr, RelOp};
use crate::code::*;
use crate::num;

const MAX_OPS: usize = 256;
const MAX_SLOTS: usize = 256;
const CLEANUP_ROUNDS: usize = 6;

/// Whether the loop consists of number instructions only.
pub fn is_numeric(code: &[Op]) -> bool {
    code.iter().all(|op| {
        matches!(
            op,
            Op::Label { .. }
                | Op::Jmp { .. }
                | Op::JTrue { .. }
                | Op::JCmp { .. }
                | Op::Arith {
                    op: ArithOp::Add | ArithOp::Sub | ArithOp::Mul | ArithOp::Div | ArithOp::Mod,
                    ..
                }
                | Op::Aug {
                    op: ArithOp::Add | ArithOp::Sub | ArithOp::Mul | ArithOp::Div | ArithOp::Mod,
                    ..
                }
                | Op::Neg { .. }
                | Op::ToNum { .. }
                | Op::Not { .. }
                | Op::Cmp { .. }
                | Op::Set { .. }
                | Op::Move { .. }
                | Op::Incr { .. }
        )
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Label,
    Arith(ArithOp),
    Neg,
    Mov,
    Not,
    Cmp(RelOp),
    Jmp,
    JTrue(bool),
    JCmp(RelOp, bool),
}

/// An instruction on slots; unused operands are `NIL`.
#[derive(Clone, Copy, Debug)]
struct Step {
    kind: Kind,
    d: u32,
    a: u32,
    b: u32,
    t: u32,
}

const NIL: u32 = u32::MAX;

#[derive(Default)]
struct Slots {
    ids: HashMap<u32, u32>,
    /// The operand each slot stands for.
    opds: Vec<Opd>,
    /// Value of a constant.
    consts: Vec<Option<f64>>,
}

impl Slots {
    fn of(&mut self, o: Opd, p: &Program) -> Option<u32> {
        if let Some(i) = self.ids.get(&o.0) {
            return Some(*i);
        }
        let c = match o.tag() {
            Tag::V | Tag::F | Tag::Global => None,
            Tag::Const => match p.consts[o.index()] {
                Const::Num(x) => Some(x),
                _ => return None,
            },
            _ => return None,
        };
        let i = self.opds.len() as u32;
        self.ids.insert(o.0, i);
        self.opds.push(o);
        self.consts.push(c);
        (self.opds.len() <= MAX_SLOTS).then_some(i)
    }
}

fn lower(code: &[Op], p: &Program, one: Opd, s: &mut Slots) -> Option<Vec<Step>> {
    let mut out = vec![];
    let f = |d| Opd::new(Tag::F, d);
    for op in code {
        let mut push = |kind, d, a, b, t| out.push(Step { kind, d, a, b, t });
        match *op {
            Op::Label { t } => push(Kind::Label, NIL, NIL, NIL, t),
            Op::Jmp { t } => push(Kind::Jmp, NIL, NIL, NIL, t),
            Op::JTrue { want, a, t } => push(Kind::JTrue(want), NIL, s.of(a, p)?, NIL, t),
            Op::JCmp { op, want, a, b, t } => {
                push(Kind::JCmp(op, want), NIL, s.of(a, p)?, s.of(b, p)?, t);
            }
            Op::Arith { op, d, a, b } => {
                let (a, b) = (s.of(a, p)?, s.of(b, p)?);
                push(Kind::Arith(op), s.of(f(d), p)?, a, b, NIL);
            }
            Op::Aug { op, to, b, d } => {
                let (to, b) = (s.of(to, p)?, s.of(b, p)?);
                push(Kind::Arith(op), to, to, b, NIL);
                if d != NONE {
                    push(Kind::Mov, s.of(f(d), p)?, to, NIL, NIL);
                }
            }
            Op::Incr { how, to, d } => {
                let to = s.of(to, p)?;
                let one = s.of(one, p)?;
                let op = match how {
                    Incr::PreInc | Incr::PostInc => ArithOp::Add,
                    _ => ArithOp::Sub,
                };
                let post = matches!(how, Incr::PostInc | Incr::PostDec);
                let result = if d == NONE {
                    None
                } else {
                    Some(s.of(f(d), p)?)
                };
                if post && let Some(d) = result {
                    push(Kind::Mov, d, to, NIL, NIL);
                }
                push(Kind::Arith(op), to, to, one, NIL);
                if !post && let Some(d) = result {
                    push(Kind::Mov, d, to, NIL, NIL);
                }
            }
            Op::Neg { d, a } | Op::ToNum { d, a } | Op::Not { d, a } => {
                let kind = match op {
                    Op::Neg { .. } => Kind::Neg,
                    Op::Not { .. } => Kind::Not,
                    _ => Kind::Mov,
                };
                let a = s.of(a, p)?;
                push(kind, s.of(f(d), p)?, a, NIL, NIL);
            }
            Op::Cmp { op, d, a, b } => {
                let (a, b) = (s.of(a, p)?, s.of(b, p)?);
                push(Kind::Cmp(op), s.of(f(d), p)?, a, b, NIL);
            }
            Op::Set { to, a } => {
                let a = s.of(a, p)?;
                push(Kind::Mov, s.of(to, p)?, a, NIL, NIL);
            }
            Op::Move { to, from } => {
                let a = s.of(Opd::new(Tag::V, from), p)?;
                push(Kind::Mov, s.of(to, p)?, a, NIL, NIL);
            }
            _ => return None,
        }
    }
    Some(out)
}

impl Step {
    fn reads(&self) -> impl Iterator<Item = u32> {
        [self.a, self.b].into_iter().filter(|s| *s != NIL)
    }
}

/// Definitions and uses of each slot.
fn count(steps: &[Step], n: usize) -> (Vec<u32>, Vec<u32>) {
    let (mut defs, mut uses) = (vec![0; n], vec![0; n]);
    for s in steps {
        if s.d != NIL {
            defs[s.d as usize] += 1;
        }
        s.reads().for_each(|r| uses[r as usize] += 1);
    }
    (defs, uses)
}

/// Removes copies and dead results until nothing changes. Slots marked in `kept` are
/// visible outside the loop.
fn clean(steps: &mut Vec<Step>, kept: &[bool], header: u32) {
    for _ in 0..CLEANUP_ROUNDS {
        let mut changed = false;
        // Forward copies within a block.
        let mut copy = vec![NIL; kept.len()];
        for s in steps.iter_mut() {
            if s.kind == Kind::Label {
                copy.fill(NIL);
                continue;
            }
            for r in [&mut s.a, &mut s.b] {
                if *r != NIL && copy[*r as usize] != NIL {
                    *r = copy[*r as usize];
                    changed = true;
                }
            }
            if s.d != NIL {
                copy[s.d as usize] = NIL;
                copy.iter_mut()
                    .filter(|c| **c == s.d)
                    .for_each(|c| *c = NIL);
                if s.kind == Kind::Mov && s.a != s.d {
                    copy[s.d as usize] = s.a;
                }
            }
        }
        // `t = x op y; v = t` computes into `v` directly.
        let (defs, uses) = count(steps, kept.len());
        for i in 1..steps.len() {
            let (s, m) = (steps[i - 1], steps[i]);
            let t = s.d;
            if m.kind == Kind::Mov
                && t != NIL
                && m.a == t
                && !kept[t as usize]
                && defs[t as usize] == 1
                && t != m.d
            {
                // Later reads of `t` read `v` as well, if they all come before `v` changes.
                let block = steps[i + 1..].iter();
                let block = block.take_while(|s| s.kind != Kind::Label);
                let (mut end, mut reads) = (i + 1, 1);
                for s in block {
                    reads += s.reads().filter(|r| *r == t).count() as u32;
                    end += 1;
                    if s.d == m.d {
                        break;
                    }
                }
                if reads < uses[t as usize] {
                    continue;
                }
                for s in &mut steps[i + 1..end] {
                    for r in [&mut s.a, &mut s.b] {
                        if *r == t {
                            *r = m.d;
                        }
                    }
                }
                steps[i - 1].d = m.d;
                (steps[i].d, steps[i].a) = (m.d, m.d);
                changed = true;
            }
        }
        // A jump to a jump goes to its target.
        let next: HashMap<u32, Step> = steps
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == Kind::Label)
            .filter_map(|(i, s)| {
                let after = steps[i..].iter().find(|s| s.kind != Kind::Label)?;
                Some((s.t, *after))
            })
            .collect();
        for s in steps.iter_mut() {
            if matches!(s.kind, Kind::Jmp | Kind::JTrue(_) | Kind::JCmp(..))
                && let Some(n) = next.get(&s.t)
                && n.kind == Kind::Jmp
                && n.t != s.t
            {
                s.t = n.t;
                changed = true;
            }
        }
        let (_, uses) = count(steps, kept.len());
        let targets: Vec<u32> = steps
            .iter()
            .filter(|s| s.kind != Kind::Label)
            .map(|s| s.t)
            .collect();
        let before = steps.len();
        steps.retain(|s| match s.kind {
            Kind::Label => s.t == header || targets.contains(&s.t),
            Kind::Mov if s.a == s.d => false,
            // Division can fail.
            Kind::Arith(ArithOp::Div | ArithOp::Mod) => true,
            _ if s.d != NIL => kept[s.d as usize] || uses[s.d as usize] > 0,
            _ => true,
        });
        changed |= steps.len() != before;
        if !changed {
            return;
        }
    }
}

/// Moves arithmetic on values that the loop never changes in front of its header.
fn hoist(steps: &mut [Step], kept: &[bool], consts: &[Option<f64>]) {
    let mut front = 0;
    loop {
        let (defs, _) = count(steps, kept.len());
        let first = steps[front..].iter().position(|s| {
            let safe = match s.kind {
                // Division can fail, and the loop may not get to it.
                Kind::Arith(ArithOp::Div | ArithOp::Mod) => {
                    consts[s.b as usize].is_some_and(|x| x != 0.0)
                }
                Kind::Arith(_) | Kind::Neg | Kind::Not | Kind::Cmp(_) => true,
                _ => false,
            };
            // What was moved already counts as unchanged.
            let fixed = |r: u32| defs[r as usize] == 0 || steps[..front].iter().any(|s| s.d == r);
            safe && !kept[s.d as usize] && defs[s.d as usize] == 1 && s.reads().all(fixed)
        });
        let Some(i) = first else { return };
        steps[front..=front + i].rotate_right(1);
        front += 1;
    }
}

/// Slots that may be read before the loop has written them.
fn live_at_start(code: &[NumOp]) -> u32 {
    let bit = |r: u8| 1u32 << r;
    let mut live = vec![0u32; code.len() + 1];
    loop {
        let mut changed = false;
        for (i, op) in code.iter().enumerate().rev() {
            let after = live[i + 1];
            let two = |d: u8, a, b| (after & !bit(d)) | bit(a) | bit(b);
            let now = match *op {
                NumOp::Add { d, a, b }
                | NumOp::Sub { d, a, b }
                | NumOp::Mul { d, a, b }
                | NumOp::Div { d, a, b }
                | NumOp::Mod { d, a, b }
                | NumOp::Cmp { d, a, b, .. } => two(d, a, b),
                NumOp::Neg { d, a } | NumOp::Mov { d, a } | NumOp::Not { d, a } => two(d, a, a),
                NumOp::Jmp { t } => live[t as usize],
                NumOp::JTrue { a, t, .. } => after | live[t as usize] | bit(a),
                NumOp::JLt { a, b, t }
                | NumOp::JNotLt { a, b, t }
                | NumOp::JLe { a, b, t }
                | NumOp::JNotLe { a, b, t }
                | NumOp::JEq { a, b, t }
                | NumOp::JNe { a, b, t } => after | live[t as usize] | bit(a) | bit(b),
                NumOp::Exit { .. } => 0,
            };
            changed |= live[i] != now;
            live[i] = now;
        }
        if !changed {
            return live[0];
        }
    }
}

impl Opt {
    /// Gives every innermost number loop of the unit a second form.
    pub fn num_loops(&mut self, u: &mut Unit) {
        let mut done = vec![];
        while let Some(s) = loops(&mut u.code)
            .into_iter()
            .find(|s| !done.contains(&s.label))
        {
            done.push(s.label);
            // An enclosing loop always contains the jumps of the inner one.
            let inner = loops(&mut u.code)
                .into_iter()
                .any(|i| i.label != s.label && i.from > s.from && i.to < s.to);
            let fits = s.to - s.from <= MAX_OPS && is_numeric(&u.code[s.from..=s.to]);
            if !inner && fits && single_entry(&mut u.code, s) {
                self.num_loop(u, s);
            }
        }
    }

    fn num_loop(&mut self, u: &mut Unit, s: Span) -> Option<()> {
        let one = self.constant(1.0);
        let mut slots = Slots::default();
        let mut steps = lower(&u.code[s.from..=s.to], &self.p, one, &mut slots)?;
        let n = slots.opds.len();
        // Globals and parameters outlive the loop, and so does anything mentioned outside.
        let mut kept: Vec<bool> = slots
            .opds
            .iter()
            .map(|o| match o.tag() {
                Tag::Global => true,
                Tag::V => o.index() < u.params,
                _ => false,
            })
            .collect();
        for (i, op) in u.code.iter_mut().enumerate() {
            if (s.from..=s.to).contains(&i) {
                continue;
            }
            op.uses(&mut self.p, &mut |x| {
                let o = match x {
                    Use::Read(o) | Use::Write(o) | Use::Update(o) => *o,
                    Use::DefF(d) => Opd::new(Tag::F, *d),
                    Use::DefV(d) | Use::Take(d) => Opd::new(Tag::V, *d),
                };
                if let Some(i) = slots.ids.get(&o.0) {
                    kept[*i as usize] = true;
                }
            });
        }
        clean(&mut steps, &kept, s.label);
        hoist(&mut steps, &kept, &slots.consts);

        // Number the slots that are left.
        let (defs, uses) = count(&steps, n);
        let mut to = vec![0u8; n];
        let mut l = NumLoop {
            integers: true,
            ..NumLoop::default()
        };
        for (used, i) in (0..n).filter(|i| defs[*i] + uses[*i] > 0).enumerate() {
            if used == LOOP_REGS {
                return None;
            }
            to[i] = used as u8;
            if let Some(x) = slots.consts[i] {
                l.integers &= num::as_int(x).is_some() && !(x == 0.0 && x.is_sign_negative());
                l.consts.push((to[i], x));
            } else if kept[i] && defs[i] > 0 {
                l.stores.push((to[i], slots.opds[i]));
                l.strict |= 1 << to[i];
            }
        }

        // The loop ends by running past its last instruction or by jumping out.
        let after = self.label();
        let mut at: HashMap<u32, u16> = HashMap::new();
        let mut pc = 0;
        for x in &steps {
            if x.kind == Kind::Label {
                at.insert(x.t, pc);
            } else {
                pc += 1;
            }
        }
        l.exits.push(after);
        for x in steps.iter().filter(|x| x.kind != Kind::Label && x.t != NIL) {
            if !at.contains_key(&x.t) {
                at.insert(x.t, pc + l.exits.len() as u16);
                l.exits.push(x.t);
            }
        }
        for x in &steps {
            let r = |s: u32| if s == NIL { 0 } else { to[s as usize] };
            let (d, a, b) = (r(x.d), r(x.a), r(x.b));
            let t = if x.t == NIL { 0 } else { at[&x.t] };
            l.code.push(match x.kind {
                Kind::Label => continue,
                Kind::Arith(op) => match op {
                    ArithOp::Add => NumOp::Add { d, a, b },
                    ArithOp::Sub => NumOp::Sub { d, a, b },
                    ArithOp::Mul => NumOp::Mul { d, a, b },
                    ArithOp::Div => NumOp::Div { d, a, b },
                    ArithOp::Mod => NumOp::Mod { d, a, b },
                    ArithOp::Pow => return None,
                },
                Kind::Neg => NumOp::Neg { d, a },
                Kind::Mov => {
                    // Copying an unset variable would not make a 0.
                    l.strict |= 1 << a;
                    NumOp::Mov { d, a }
                }
                Kind::Not => NumOp::Not { d, a },
                Kind::Cmp(op) => NumOp::Cmp { op, d, a, b },
                Kind::Jmp => NumOp::Jmp { t },
                Kind::JTrue(want) => NumOp::JTrue { want, a, t },
                Kind::JCmp(op, want) => {
                    let (a, b) = match op {
                        RelOp::Gt | RelOp::Ge => (b, a),
                        _ => (a, b),
                    };
                    match (op, want) {
                        (RelOp::Lt | RelOp::Gt, true) => NumOp::JLt { a, b, t },
                        (RelOp::Lt | RelOp::Gt, false) => NumOp::JNotLt { a, b, t },
                        (RelOp::Le | RelOp::Ge, true) => NumOp::JLe { a, b, t },
                        (RelOp::Le | RelOp::Ge, false) => NumOp::JNotLe { a, b, t },
                        (RelOp::Eq, true) | (RelOp::Ne, false) => NumOp::JEq { a, b, t },
                        (RelOp::Eq, false) | (RelOp::Ne, true) => NumOp::JNe { a, b, t },
                    }
                }
            });
        }
        for i in 0..l.exits.len() {
            l.code.push(NumOp::Exit { i: i as u16 });
        }
        l.integers &= !l.code.iter().any(|op| {
            matches!(
                op,
                NumOp::Mul { .. } | NumOp::Div { .. } | NumOp::Mod { .. }
            )
        });
        // Only what the first instructions read has to be loaded, and whatever is stored,
        // because the loop may leave before writing it.
        let live = live_at_start(&l.code) | l.stores.iter().fold(0, |m, s| m | 1 << s.0);
        for i in (0..n).filter(|i| defs[*i] + uses[*i] > 0) {
            if slots.consts[i].is_none() && live & 1 << to[i] != 0 {
                l.loads.push((to[i], slots.opds[i]));
            }
        }

        let id = self.p.loops.len() as u32;
        self.p.loops.push(l);
        u.code.insert(s.to + 1, Op::Label { t: after });
        u.code.insert(s.from + 1, Op::NumLoop { id });
        Some(())
    }
}
