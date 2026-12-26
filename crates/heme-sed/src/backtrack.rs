//! Backtracking VM for patterns with backreferences.
//!
//! Like Blood, it picks matches in PCRE priority order and bounds the work.
use crate::regex::{Assert, ByteSet, Caps, Node, Span};

/// Backtracks allowed per start offset.
const STEPS: u64 = 10_000_000;
const MAX_OPS: usize = 32_768;

#[derive(Debug)]
pub struct Limit;

enum Op {
    Set(ByteSet),
    /// Greedy repetition of one byte set.
    Run {
        set: ByteSet,
        min: usize,
        max: usize,
    },
    Assert(Assert),
    /// Closes group `.0`, whose start was remembered in slot `.1`. Until then a reference to the
    /// group sees its previous iteration.
    Close(usize, usize),
    Split(usize, usize),
    Jump(usize),
    Backref(usize),
    /// Remembers where a loop body or a group started.
    Mark(usize),
    /// Leaves the loop when its body matched empty.
    Check(usize, usize),
    Match,
}

enum Undo {
    Slot(usize, usize),
    /// Resume `pc` at `pos`.
    Resume(usize, usize),
    /// Give back one byte of a `Run` at a time.
    Shrink {
        pc: usize,
        lo: usize,
        pos: usize,
    },
}

pub struct Program {
    ops: Vec<Op>,
    slots: Vec<usize>,
    undo: Vec<Undo>,
    first: Option<ByteSet>,
    icase: bool,
}

const NONE: usize = usize::MAX;

struct Compiler {
    ops: Vec<Op>,
    slots: usize,
}

impl Compiler {
    fn emit(&mut self, op: Op) -> Option<usize> {
        if self.ops.len() >= MAX_OPS {
            return None;
        }
        self.ops.push(op);
        Some(self.ops.len() - 1)
    }

    fn node(&mut self, n: &Node) -> Option<()> {
        match n {
            Node::Set(s) => drop(self.emit(Op::Set(*s))?),
            Node::Assert(a) => drop(self.emit(Op::Assert(*a))?),
            Node::Backref(i) => drop(self.emit(Op::Backref(usize::from(*i)))?),
            Node::Concat(v) => {
                for x in v {
                    self.node(x)?;
                }
            }
            Node::Group(i, b) => {
                let i = *i as usize;
                let slot = self.slots;
                self.slots += 1;
                self.emit(Op::Mark(slot))?;
                self.node(b)?;
                self.emit(Op::Close(i, slot))?;
            }
            Node::Alt(v) => {
                let mut ends = vec![];
                for (k, x) in v.iter().enumerate() {
                    if k + 1 == v.len() {
                        self.node(x)?;
                        break;
                    }
                    let split = self.emit(Op::Split(0, 0))?;
                    self.node(x)?;
                    ends.push(self.emit(Op::Jump(0))?);
                    self.ops[split] = Op::Split(split + 1, self.ops.len());
                }
                for e in ends {
                    self.ops[e] = Op::Jump(self.ops.len());
                }
            }
            Node::Repeat { min, max, node } => {
                let (min, bound) = (*min as usize, max.map(|m| m as usize));
                // PCRE2's repetition limit.
                if min > 65_535 || bound.is_some_and(|m| m > 65_535) {
                    return None;
                }
                // Blood spells `\<` and `\>` as a pair of lookarounds here, and a quantifier
                // after them binds to the second one only.
                if let Node::Assert(a @ (Assert::WordStart | Assert::WordEnd)) = **node {
                    let start = a == Assert::WordStart;
                    self.emit(Op::Assert(Assert::Before(!start)))?;
                    if min > 0 {
                        self.emit(Op::Assert(Assert::After(start)))?;
                    }
                    return Some(());
                }
                if let Node::Set(set) = **node {
                    let max = bound.unwrap_or(NONE);
                    self.emit(Op::Run { set, min, max })?;
                    return Some(());
                }
                for _ in 0..min {
                    self.node(node)?;
                }
                if let Some(max) = bound {
                    let mut splits = vec![];
                    for _ in min..max {
                        splits.push(self.emit(Op::Split(0, 0))?);
                        self.node(node)?;
                    }
                    for s in splits {
                        self.ops[s] = Op::Split(s + 1, self.ops.len());
                    }
                } else {
                    let slot = self.slots;
                    self.slots += 1;
                    let split = self.emit(Op::Split(0, 0))?;
                    self.emit(Op::Mark(slot))?;
                    self.node(node)?;
                    self.emit(Op::Check(slot, split))?;
                    self.ops[split] = Op::Split(split + 1, self.ops.len());
                }
            }
        }
        Some(())
    }
}

fn first_set(n: &Node) -> Option<ByteSet> {
    match n {
        Node::Set(s) => Some(*s),
        Node::Group(_, b) => first_set(b),
        Node::Concat(v) => first_set(v.first()?),
        Node::Repeat { min, node, .. } if *min > 0 => first_set(node),
        _ => None,
    }
}

fn is_word(b: Option<&u8>) -> bool {
    b.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn holds(a: Assert, hay: &[u8], at: usize) -> bool {
    let before = at.checked_sub(1).and_then(|p| hay.get(p));
    let after = hay.get(at);
    match a {
        Assert::Start => at == 0,
        Assert::End => at == hay.len(),
        Assert::LineStart => before.is_none_or(|b| *b == b'\n'),
        Assert::LineEnd => after.is_none_or(|b| *b == b'\n'),
        Assert::Word => is_word(before) != is_word(after),
        Assert::NotWord => is_word(before) == is_word(after),
        Assert::WordStart => !is_word(before) && is_word(after),
        Assert::WordEnd => is_word(before) && !is_word(after),
        Assert::Before(w) => is_word(before) == w,
        Assert::After(w) => is_word(after) == w,
    }
}

impl Program {
    pub fn new(root: &Node, groups: u32, icase: bool) -> Option<Self> {
        let mut c = Compiler {
            ops: vec![],
            slots: 2 * (groups as usize + 1),
        };
        c.node(root)?;
        c.emit(Op::Match)?;
        Some(Self {
            slots: vec![NONE; c.slots],
            ops: c.ops,
            undo: vec![],
            first: first_set(root),
            icase,
        })
    }

    pub fn search(&mut self, hay: &[u8], from: usize) -> Result<Option<Caps>, Limit> {
        // The per-start limit alone cannot stop a pattern that fails cheaply at every offset.
        let per_byte = 64 + 2 * self.ops.len() as u64;
        let mut budget = 4 * STEPS + per_byte * hay.len() as u64;
        for at in from..=hay.len() {
            if let Some(f) = &self.first
                && !hay.get(at).is_some_and(|b| f.has(*b))
            {
                continue;
            }
            let mut steps = STEPS.min(budget);
            let before = steps;
            if let Some(end) = self.run(hay, at, &mut steps)? {
                let mut caps = Caps::default();
                for (i, c) in caps.iter_mut().enumerate().skip(1) {
                    if let Some(&[lo, hi]) = self.slots.get(2 * i..2 * i + 2)
                        && lo != NONE
                    {
                        *c = Some(Span { lo, hi });
                    }
                }
                caps[0] = Some(Span { lo: at, hi: end });
                return Ok(Some(caps));
            }
            budget -= before - steps;
        }
        Ok(None)
    }

    fn set(&mut self, slot: usize, v: usize) {
        self.undo.push(Undo::Slot(slot, self.slots[slot]));
        self.slots[slot] = v;
    }

    fn run(&mut self, hay: &[u8], start: usize, steps: &mut u64) -> Result<Option<usize>, Limit> {
        self.slots.fill(NONE);
        self.undo.clear();
        let (mut pc, mut at) = (0, start);
        loop {
            let ok = match self.ops[pc] {
                Op::Match => return Ok(Some(at)),
                Op::Set(s) => {
                    let hit = hay.get(at).is_some_and(|b| s.has(*b));
                    at += usize::from(hit);
                    pc += 1;
                    hit
                }
                Op::Run { set, min, max } => {
                    let rest = &hay[at..];
                    let n = rest
                        .iter()
                        .take(max)
                        .position(|b| !set.has(*b))
                        .unwrap_or(rest.len().min(max));
                    pc += 1;
                    if n > min {
                        let (lo, pos) = (at + min, at + n - 1);
                        self.undo.push(Undo::Shrink { pc, lo, pos });
                    }
                    at += n;
                    n >= min
                }
                Op::Assert(a) => {
                    pc += 1;
                    holds(a, hay, at)
                }
                Op::Close(i, slot) => {
                    self.set(2 * i, self.slots[slot]);
                    self.set(2 * i + 1, at);
                    pc += 1;
                    true
                }
                Op::Mark(s) => {
                    self.set(s, at);
                    pc += 1;
                    true
                }
                Op::Check(s, head) => {
                    pc = if self.slots[s] == at { pc + 1 } else { head };
                    true
                }
                Op::Jump(t) => {
                    pc = t;
                    true
                }
                Op::Split(a, b) => {
                    self.undo.push(Undo::Resume(b, at));
                    pc = a;
                    true
                }
                Op::Backref(i) => {
                    let (lo, hi) = (self.slots[2 * i], self.slots[2 * i + 1]);
                    pc += 1;
                    if lo == NONE {
                        false
                    } else {
                        let want = &hay[lo..hi];
                        let hit = hay.get(at..at + want.len()).is_some_and(|got| {
                            got == want || (self.icase && got.eq_ignore_ascii_case(want))
                        });
                        at += want.len();
                        hit
                    }
                }
            };
            if ok {
                continue;
            }
            loop {
                match self.undo.pop() {
                    None => return Ok(None),
                    Some(Undo::Slot(s, v)) => self.slots[s] = v,
                    Some(Undo::Resume(p, a)) => {
                        (pc, at) = (p, a);
                        break;
                    }
                    Some(Undo::Shrink { pc: p, lo, pos }) => {
                        if pos > lo {
                            let pos = pos - 1;
                            self.undo.push(Undo::Shrink { pc: p, lo, pos });
                        }
                        (pc, at) = (p, pos);
                        break;
                    }
                }
            }
            if *steps == 0 {
                return Err(Limit);
            }
            *steps -= 1;
        }
    }
}
