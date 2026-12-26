//! Bounded backtracking matcher for `-P` syntax (lookaround, backreferences, `\K`, atomic groups)
//! and for the default dialect's one-symbol `(?!X)`.
//!
//! Work is bounded the way the Blood engine bounds it: a step budget per start offset and a larger
//! ceiling for a whole search, so a catastrophic pattern reports a match-limit error.
use super::parse::{Bound, INF, LookKind, PCRE_MAX_REPEAT, Part, Refused, Res, Tree};
use super::sets::{RAW_BASE, RAW_END, Set};
use bstr::ByteSlice;
use memchr::memmem;
use std::cell::RefCell;

const STEP_BUDGET: u64 = 10_000_000;
const INSN_BUDGET: u64 = 33_554_432;
const MAX_TRAIL: usize = 2_097_152;
const MAX_OPS: usize = 32_768;
const MAX_LOOKBEHIND: u64 = 256;
const UNIT: u64 = 16;

/// A search spent its work budget.
#[derive(Clone, Copy, Debug)]
pub struct LimitExceeded;

type Span = (usize, usize);

#[derive(Clone, Debug)]
struct Class {
    ascii: [bool; 128],
    wide: Vec<(u32, u32)>,
    /// Every non-ASCII member is a raw byte, so one unit is always one byte.
    byte_units: bool,
}

impl Class {
    fn new(s: &Set) -> Class {
        let mut ascii = [false; 128];
        for c in 0..128 {
            ascii[c as usize] = s.contains(c);
        }
        let wide: Vec<_> =
            s.0.iter()
                .filter(|r| r.1 > 128)
                .map(|r| (r.0.max(128), r.1))
                .collect();
        Class {
            ascii,
            byte_units: wide
                .first()
                .is_some_and(|f| f.0 >= RAW_BASE && wide.last().unwrap().1 <= RAW_END),
            wide,
        }
    }

    fn wide(&self, c: u32) -> bool {
        let i = self.wide.partition_point(|r| r.1 <= c);
        self.wide.get(i).is_some_and(|r| r.0 <= c)
    }

    /// Bytes consumed by one unit at `pos`, or 0.
    fn next(&self, hay: &[u8], pos: usize) -> usize {
        let Some(&b) = hay.get(pos) else { return 0 };
        if b < 128 {
            return usize::from(self.ascii[b as usize]);
        }
        if self.wide.is_empty() {
            return 0;
        }
        if self.wide(RAW_BASE + u32::from(b) - 128) {
            return 1;
        }
        match decode(hay, pos) {
            Some((c, w)) if self.wide(c) => w,
            _ => 0,
        }
    }
}

pub fn decode(hay: &[u8], pos: usize) -> Option<(u32, usize)> {
    let (c, w) = bstr::decode_utf8(hay.get(pos..)?);
    c.map(|c| (c as u32, w))
}

fn prev_scalar(hay: &[u8], pos: usize) -> Option<usize> {
    let (c, w) = bstr::decode_last_utf8(&hay[..pos]);
    c.map(|_| pos - w)
}

#[derive(Clone, Copy, Debug)]
enum Anchor {
    StartText,
    StartSearch,
    EndText,
    EndTextOptNl(bool),
    StartLine,
    EndLine,
    StartLineCrlf,
    EndLineCrlf,
}

#[derive(Clone, Debug)]
enum Op {
    Lit(Box<[u8]>),
    Set(usize),
    Rep {
        set: usize,
        min: u64,
        max: u64,
        lazy: bool,
        possessive: bool,
    },
    Anchor(Anchor),
    Word {
        set: usize,
        unicode: bool,
        kind: Bound,
    },
    Not {
        set: usize,
        unicode: bool,
    },
    Jump(usize),
    Split(usize, usize),
    Keep,
    Open(usize),
    Close(usize),
    LoopEnter(usize),
    LoopCheck {
        slot: usize,
        exit: usize,
    },
    AtomSave(usize),
    AtomCut(usize),
    Backref {
        group: usize,
        icase: bool,
        unicode: bool,
    },
    Look(usize),
    Grapheme {
        raw: bool,
    },
    AtTarget,
    Match,
}

#[derive(Clone, Copy, Debug)]
struct Width {
    min: u64,
    max: u64,
    bounded: bool,
}

struct Sub {
    kind: LookKind,
    /// Entry point and width bounds of each alternative, tried in order.
    arms: Vec<(usize, u64, u64)>,
    max: u64,
    byte_units: bool,
}

pub struct Backtrack {
    ops: Vec<Op>,
    sets: Vec<Class>,
    subs: Vec<Sub>,
    captures: usize,
    loops: usize,
    atoms: usize,
    anchored: bool,
    anchored_search: bool,
    /// Candidate starts step one scalar instead of one byte.
    unicode: bool,
    min_len: usize,
    /// Bytes a match can start with; `None` when a match may be empty or start anywhere.
    start: Option<Box<[bool; 256]>>,
    /// A byte string every matching haystack contains.
    required: Option<memmem::Finder<'static>>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

#[derive(Default)]
struct Scratch {
    caps: Vec<Option<usize>>,
    open: Vec<Option<usize>>,
    loops: Vec<Option<usize>>,
    trail: Vec<(Slot, usize, Option<usize>)>,
    choices: Vec<Choice>,
    atoms: Vec<usize>,
    search_start: usize,
    steps: u64,
    insns: u64,
    total_steps: u64,
    total_insns: u64,
    insn_ceiling: u64,
}

#[derive(Clone, Copy)]
enum Slot {
    Cap,
    Open,
    Loop,
}

#[derive(Clone, Copy)]
enum Retry {
    No,
    /// Greedy repetition: give back one unit at a time down to this offset.
    Back {
        floor: usize,
        bytes: bool,
    },
    /// Lazy repetition: take one more unit, at most this many times.
    More {
        set: usize,
        left: u64,
    },
}

#[derive(Clone, Copy)]
struct Choice {
    pc: usize,
    trail: usize,
    pos: usize,
    retry: Retry,
}

#[derive(PartialEq)]
enum Out {
    Matched,
    NoMatch,
    Over,
}

struct Compiler<'t> {
    t: &'t Tree,
    text_len: usize,
    ops: Vec<Op>,
    subs: Vec<Sub>,
    pending: Vec<(usize, usize)>,
    loops: usize,
    atoms: usize,
}

impl Compiler<'_> {
    fn fail<T>(&self, why: &str) -> Res<T> {
        Err(Refused {
            from: 0,
            to: self.text_len,
            why: why.into(),
        })
    }

    fn emit(&mut self, op: Op) -> Res<usize> {
        if self.ops.len() >= MAX_OPS {
            return self.fail("pattern exceeds the 32768 instruction budget");
        }
        self.ops.push(op);
        Ok(self.ops.len() - 1)
    }

    /// The exact bytes `id` matches, when it is a plain run of characters.
    fn exact(&self, id: usize, out: &mut Vec<u8>) -> bool {
        match &self.t.parts[id] {
            Part::Nothing => true,
            Part::Sym(s) => match self.t.sets[*s].single() {
                Some(c) if c >= RAW_BASE => {
                    out.push((c - RAW_BASE + 128) as u8);
                    true
                }
                Some(c) => match char::from_u32(c) {
                    Some(c) => {
                        out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                        true
                    }
                    None => false,
                },
                None => false,
            },
            Part::Series(kids) => kids.iter().all(|k| self.exact(*k, out)),
            _ => false,
        }
    }

    fn lower(&mut self, id: usize) -> Res<()> {
        let t = self.t;
        match &t.parts[id] {
            Part::Nothing => {}
            Part::Sym(s) => {
                let mut lit = vec![];
                if self.exact(id, &mut lit) {
                    self.emit(Op::Lit(lit.into()))?;
                } else {
                    self.emit(Op::Set(*s))?;
                }
            }
            Part::AtStart => drop(self.emit(Op::Anchor(Anchor::StartText))?),
            Part::AtEnd => drop(self.emit(Op::Anchor(Anchor::EndText))?),
            Part::StartSearch => drop(self.emit(Op::Anchor(Anchor::StartSearch))?),
            Part::EndTextOptNl(c) => drop(self.emit(Op::Anchor(Anchor::EndTextOptNl(*c)))?),
            Part::LineStart(c) => {
                let a = if *c {
                    Anchor::StartLineCrlf
                } else {
                    Anchor::StartLine
                };
                self.emit(Op::Anchor(a))?;
            }
            Part::LineEnd(c) => {
                let a = if *c {
                    Anchor::EndLineCrlf
                } else {
                    Anchor::EndLine
                };
                self.emit(Op::Anchor(a))?;
            }
            Part::Not { set, unicode } => {
                self.emit(Op::Not {
                    set: *set,
                    unicode: *unicode,
                })?;
            }
            Part::WordBound { set, unicode, kind } => {
                self.emit(Op::Word {
                    set: *set,
                    unicode: *unicode,
                    kind: *kind,
                })?;
            }
            Part::Series(kids) => {
                let mut i = 0;
                while i < kids.len() {
                    let mut lit = vec![];
                    while i < kids.len() {
                        let len = lit.len();
                        if !self.exact(kids[i], &mut lit) {
                            lit.truncate(len);
                            break;
                        }
                        i += 1;
                    }
                    if !lit.is_empty() {
                        self.emit(Op::Lit(lit.into()))?;
                    }
                    if i < kids.len() {
                        self.lower(kids[i])?;
                        i += 1;
                    }
                }
            }
            Part::Choice(kids) => {
                let mut jumps = vec![];
                for (i, k) in kids.iter().enumerate() {
                    if i + 1 == kids.len() {
                        self.lower(*k)?;
                        break;
                    }
                    let split = self.emit(Op::Split(0, 0))?;
                    self.lower(*k)?;
                    jumps.push(self.emit(Op::Jump(0))?);
                    self.ops[split] = Op::Split(split + 1, self.ops.len());
                }
                let exit = self.ops.len();
                for j in jumps {
                    self.ops[j] = Op::Jump(exit);
                }
            }
            Part::Capture { idx, body } => {
                self.emit(Op::Open(*idx))?;
                self.lower(*body)?;
                self.emit(Op::Close(*idx))?;
            }
            Part::Atomic(body) => {
                let slot = self.atoms;
                self.atoms += 1;
                self.emit(Op::AtomSave(slot))?;
                self.lower(*body)?;
                self.emit(Op::AtomCut(slot))?;
            }
            Part::Repeat {
                body,
                min,
                max,
                possessive,
                lazy,
            } => self.repeat(*body, *min, *max, *possessive, *lazy)?,
            Part::Backref {
                idx,
                icase,
                unicode,
            } => {
                self.emit(Op::Backref {
                    group: *idx,
                    icase: *icase,
                    unicode: *unicode,
                })?;
            }
            Part::ResetStart => drop(self.emit(Op::Keep)?),
            Part::Grapheme { raw } => drop(self.emit(Op::Grapheme { raw: *raw })?),
            Part::Look { kind, body } => self.look(*kind, *body)?,
        }
        Ok(())
    }

    fn look(&mut self, kind: LookKind, body: usize) -> Res<()> {
        let behind = matches!(kind, LookKind::PosBehind | LookKind::NegBehind);
        let mut byte_units = false;
        let mut w = Width {
            min: 0,
            max: 0,
            bounded: true,
        };
        if behind {
            w = self.width(body, false, 0);
            if !w.bounded || w.max > MAX_LOOKBEHIND {
                return self.fail("lookbehind must have a bounded width of at most 256 scalars");
            }
            if self.raw_bytes(body, 0) {
                w = self.width(body, true, 0);
                if !w.bounded {
                    return self.fail("lookbehind over raw bytes must have a bounded byte width");
                }
                byte_units = true;
            }
        }
        let id = self.subs.len();
        self.subs.push(Sub {
            kind,
            arms: vec![(0, w.min, w.max)],
            max: w.max,
            byte_units,
        });
        self.pending.push((id, body));
        self.emit(Op::Look(id))?;
        Ok(())
    }

    fn repeat(&mut self, body: usize, min: u64, max: u64, possessive: bool, lazy: bool) -> Res<()> {
        if max == 0 {
            return Ok(());
        }
        let mut sym = body;
        while let Part::Atomic(b) = self.t.parts[sym] {
            sym = b;
        }
        if let Part::Sym(set) = self.t.parts[sym] {
            self.emit(Op::Rep {
                set,
                min,
                max,
                lazy: lazy && min != max,
                possessive: possessive || min == max,
            })?;
            return Ok(());
        }
        let atom = possessive.then(|| {
            self.atoms += 1;
            self.atoms - 1
        });
        if let Some(slot) = atom {
            self.emit(Op::AtomSave(slot))?;
        }
        let split = |lazy: bool, body: usize, exit: usize| {
            if lazy {
                Op::Split(exit, body)
            } else {
                Op::Split(body, exit)
            }
        };
        for _ in 0..min {
            self.lower(body)?;
        }
        if max == INF {
            let slot = self.loops;
            self.loops += 1;
            let top = self.emit(Op::Split(0, 0))?;
            self.emit(Op::LoopEnter(slot))?;
            self.lower(body)?;
            let check = self.emit(Op::LoopCheck { slot, exit: 0 })?;
            self.emit(Op::Jump(top))?;
            let exit = self.ops.len();
            self.ops[check] = Op::LoopCheck { slot, exit };
            self.ops[top] = split(lazy, top + 1, exit);
        } else {
            let mut splits = vec![];
            for _ in min..max {
                splits.push(self.emit(Op::Split(0, 0))?);
                self.lower(body)?;
            }
            let exit = self.ops.len();
            for s in splits {
                self.ops[s] = split(lazy, s + 1, exit);
            }
        }
        if let Some(slot) = atom {
            self.emit(Op::AtomCut(slot))?;
        }
        Ok(())
    }

    /// Width bounds in scalars, or in bytes when `bytes` is set.
    fn width(&self, id: usize, bytes: bool, visiting: u64) -> Width {
        let fixed = |n| Width {
            min: n,
            max: n,
            bounded: true,
        };
        let open = |min| Width {
            min,
            max: 0,
            bounded: false,
        };
        match &self.t.parts[id] {
            Part::Sym(s) => {
                if !bytes {
                    return fixed(1);
                }
                let len = |c: u32| match c {
                    0..0x80 => 1,
                    0x80..0x800 => 2,
                    0x800..0x1_0000 => 3,
                    c if c >= RAW_BASE => 1,
                    _ => 4,
                };
                let set = &self.t.sets[*s];
                let points = set.0.iter().flat_map(|r| {
                    [r.0, r.1 - 1]
                        .into_iter()
                        .chain((r.0 < RAW_BASE && r.1 > RAW_BASE).then_some(RAW_BASE - 1))
                });
                let lens: Vec<u64> = points.map(len).collect();
                Width {
                    min: lens.iter().copied().min().unwrap_or(0),
                    max: lens.iter().copied().max().unwrap_or(0),
                    bounded: true,
                }
            }
            Part::Grapheme { .. } => open(1),
            Part::Capture { body, .. } | Part::Atomic(body) => self.width(*body, bytes, visiting),
            Part::Backref {
                idx,
                icase,
                unicode,
            } => {
                let Some(body) = self.backref_body(*idx, visiting) else {
                    return open(0);
                };
                let seen = visiting | 1 << (idx - 1);
                if bytes && *icase && *unicode {
                    let sw = self.width(body, false, seen);
                    let min = if self.raw_bytes(body, seen) {
                        self.width(body, true, seen).min.div_ceil(4)
                    } else {
                        sw.min
                    };
                    let max = sw.max.saturating_mul(4);
                    return Width {
                        min,
                        max,
                        bounded: sw.bounded && max <= MAX_LOOKBEHIND * 4,
                    };
                }
                self.width(body, bytes, seen)
            }
            Part::Series(kids) => kids.iter().fold(fixed(0), |a, k| {
                let w = self.width(*k, bytes, visiting);
                Width {
                    min: a.min.saturating_add(w.min),
                    max: a.max.saturating_add(w.max),
                    bounded: a.bounded && w.bounded,
                }
            }),
            Part::Choice(kids) => kids
                .iter()
                .map(|k| self.width(*k, bytes, visiting))
                .reduce(|a, w| Width {
                    min: a.min.min(w.min),
                    max: a.max.max(w.max),
                    bounded: a.bounded && w.bounded,
                })
                .unwrap_or(fixed(0)),
            Part::Repeat { body, min, max, .. } => {
                let w = self.width(*body, bytes, visiting);
                let lo = min.saturating_mul(w.min);
                if *max == INF {
                    return if w.bounded && w.max == 0 {
                        fixed(0)
                    } else {
                        open(lo)
                    };
                }
                let hi = max.saturating_mul(w.max);
                let cap = if bytes {
                    MAX_LOOKBEHIND * 4
                } else {
                    MAX_LOOKBEHIND
                };
                Width {
                    min: lo,
                    max: hi,
                    bounded: w.bounded && hi <= cap,
                }
            }
            _ => fixed(0),
        }
    }

    fn backref_body(&self, idx: usize, visiting: u64) -> Option<usize> {
        if idx == 0 || idx > 64 || visiting & (1 << (idx - 1)) != 0 {
            return None;
        }
        self.t
            .group_bodies
            .get(idx - 1)
            .copied()
            .filter(|b| *b != usize::MAX)
    }

    fn raw_bytes(&self, id: usize, visiting: u64) -> bool {
        match &self.t.parts[id] {
            Part::Sym(s) => self.t.sets[*s].has_raw_bytes(),
            Part::Capture { body, .. } | Part::Atomic(body) => self.raw_bytes(*body, visiting),
            Part::Series(k) | Part::Choice(k) => k.iter().any(|k| self.raw_bytes(*k, visiting)),
            Part::Repeat { body, max, .. } => *max > 0 && self.raw_bytes(*body, visiting),
            Part::Grapheme { raw } => *raw,
            Part::Backref { idx, .. } => self
                .backref_body(*idx, visiting)
                .is_none_or(|b| self.raw_bytes(b, visiting | 1 << (idx - 1))),
            _ => false,
        }
    }

    fn cost(&self, id: usize) -> u64 {
        const CAP: u64 = MAX_OPS as u64 + 1;
        let c = match &self.t.parts[id] {
            Part::Capture { body, .. } | Part::Atomic(body) | Part::Look { body, .. } => {
                self.cost(*body) + 2
            }
            Part::Series(kids) => kids
                .iter()
                .fold(0, |s: u64, k| (s + self.cost(*k)).min(CAP))
                .max(1),
            Part::Choice(kids) => kids
                .iter()
                .fold(0, |s: u64, k| (s + self.cost(*k) + 2).min(CAP)),
            Part::Repeat {
                body,
                min,
                max,
                possessive,
                ..
            } => {
                if *max == 0 {
                    return 1;
                }
                let extra = if *possessive { 2 } else { 0 };
                if matches!(self.t.parts[*body], Part::Sym(_))
                    && *min <= PCRE_MAX_REPEAT
                    && (*max == INF || *max <= PCRE_MAX_REPEAT)
                {
                    return 1 + extra;
                }
                let step = self.cost(*body).max(1);
                if *max == INF {
                    let reps = if *min <= 1 { 1 } else { min.saturating_add(1) };
                    reps.saturating_mul(step).saturating_add(4 + extra)
                } else {
                    max.saturating_mul(step).saturating_add(max - min + extra)
                }
            }
            _ => 1,
        };
        c.min(CAP)
    }

    /// Whether every alternative starts with `want`.
    fn starts_with(&self, id: usize, want: fn(&Part) -> bool) -> bool {
        match &self.t.parts[id] {
            Part::Capture { body, .. } | Part::Atomic(body) => self.starts_with(*body, want),
            Part::Series(kids) => kids.first().is_some_and(|k| self.starts_with(*k, want)),
            Part::Choice(kids) => kids.iter().all(|k| self.starts_with(*k, want)),
            Part::Repeat { body, min, .. } => *min >= 1 && self.starts_with(*body, want),
            p => want(p),
        }
    }

    /// Adds the bytes `id` can start with to `out`; returns whether `id` can match empty.
    fn first(&self, id: usize, out: &mut [bool; 256]) -> bool {
        match &self.t.parts[id] {
            Part::Sym(s) => {
                let set = &self.t.sets[*s];
                for (b, slot) in out.iter_mut().enumerate() {
                    let b = b as u32;
                    *slot |= if b < 128 {
                        set.contains(b)
                    } else {
                        set.contains(RAW_BASE + b - 128)
                            || (b >= 0xC2 && set.0.iter().any(|r| r.1 > 128 && r.0 < RAW_BASE))
                    };
                }
                false
            }
            Part::Capture { body, .. } | Part::Atomic(body) => self.first(*body, out),
            Part::Series(kids) => kids.iter().all(|k| self.first(*k, out)),
            Part::Choice(kids) => kids.iter().fold(false, |e, k| self.first(*k, out) | e),
            Part::Repeat { body, min, max, .. } => *max == 0 || self.first(*body, out) || *min == 0,
            Part::Backref { .. } | Part::Grapheme { .. } => {
                *out = [true; 256];
                true
            }
            _ => true,
        }
    }

    /// Collects byte runs every match must contain. `run` is the run still being extended.
    fn required(&self, id: usize, run: &mut Vec<u8>, best: &mut Vec<u8>) {
        fn flush(run: &mut Vec<u8>, best: &mut Vec<u8>) {
            if run.len() > best.len() {
                *best = std::mem::take(run);
            }
            run.clear();
        }
        let len = run.len();
        if matches!(self.t.parts[id], Part::Sym(_)) && self.exact(id, run) {
            return;
        }
        run.truncate(len);
        match &self.t.parts[id] {
            Part::Series(kids) => {
                for k in kids {
                    self.required(*k, run, best);
                }
            }
            Part::Capture { body, .. } | Part::Atomic(body) => self.required(*body, run, best),
            Part::Repeat { body, min, .. } if *min >= 1 => {
                flush(run, best);
                self.required(*body, run, best);
                flush(run, best);
            }
            Part::Nothing => {}
            _ => flush(run, best),
        }
    }
}

impl Backtrack {
    /// Compiles `t`; `text_len` is the pattern length that whole-pattern refusals report.
    pub fn new(t: &Tree, text_len: usize) -> Res<Backtrack> {
        let mut c = Compiler {
            t,
            text_len,
            ops: vec![],
            subs: vec![],
            pending: vec![],
            loops: 0,
            atoms: 0,
        };
        if c.cost(t.root) > MAX_OPS as u64 {
            return c.fail("pattern exceeds the 32768 instruction budget");
        }
        c.lower(t.root)?;
        c.emit(Op::Match)?;
        let mut i = 0;
        while i < c.pending.len() {
            let (id, body) = c.pending[i];
            i += 1;
            let behind = matches!(c.subs[id].kind, LookKind::PosBehind | LookKind::NegBehind);
            let bytes = c.subs[id].byte_units;
            let arms = match &t.parts[body] {
                Part::Choice(kids) if behind && t.look_top_alts.contains(&body) => kids.clone(),
                _ => vec![body],
            };
            c.subs[id].arms.clear();
            for arm in arms {
                let w = c.width(arm, bytes, 0);
                let entry = c.ops.len();
                c.subs[id].arms.push((entry, w.min, w.max));
                c.lower(arm)?;
                c.emit(if behind { Op::AtTarget } else { Op::Match })?;
            }
        }
        let raw = t.sets.iter().any(Set::has_raw_bytes)
            || t.parts
                .iter()
                .any(|p| matches!(p, Part::Grapheme { raw: true }));
        let mut start = Box::new([false; 256]);
        let can_be_empty = c.first(t.root, &mut start);
        let (mut run, mut best) = (vec![], vec![]);
        c.required(t.root, &mut run, &mut best);
        if run.len() > best.len() {
            best = run;
        }
        Ok(Backtrack {
            anchored: c.starts_with(t.root, |p| matches!(p, Part::AtStart)),
            anchored_search: c.starts_with(t.root, |p| matches!(p, Part::StartSearch)),
            unicode: t.unicode_at_end && !raw,
            min_len: c.width(t.root, true, 0).min as usize,
            start: (!can_be_empty).then_some(start),
            required: (!best.is_empty()).then(|| memmem::Finder::new(&best).into_owned()),
            sets: t.sets.iter().map(Class::new).collect(),
            captures: t.captures,
            ops: c.ops,
            subs: c.subs,
            loops: c.loops,
            atoms: c.atoms,
        })
    }

    /// A byte string that every line with a match contains.
    pub fn required(&self) -> Option<&memmem::Finder<'static>> {
        self.required.as_ref()
    }

    pub fn find(&self, hay: &[u8], at: usize) -> Result<Option<Span>, LimitExceeded> {
        self.search(hay, at, |s| {
            (s.caps[0].unwrap_or(0), s.caps[1].unwrap_or(0))
        })
    }

    pub fn captures(
        &self,
        hay: &[u8],
        at: usize,
    ) -> Result<Option<Vec<Option<Span>>>, LimitExceeded> {
        self.search(hay, at, |s| {
            s.caps
                .chunks(2)
                .map(|c| Some((c[0]?, c[1]?)))
                .collect::<Vec<_>>()
        })
    }

    fn search<T>(
        &self,
        hay: &[u8],
        at: usize,
        take: impl FnOnce(&Scratch) -> T,
    ) -> Result<Option<T>, LimitExceeded> {
        if at > hay.len() || hay.len() < self.min_len || (self.anchored && at > 0) {
            return Ok(None);
        }
        SCRATCH.with_borrow_mut(|s| self.search_with(hay, at, s, take))
    }

    fn search_with<T>(
        &self,
        hay: &[u8],
        at: usize,
        s: &mut Scratch,
        take: impl FnOnce(&Scratch) -> T,
    ) -> Result<Option<T>, LimitExceeded> {
        let per_byte = 64 + 2 * self.ops.len() as u64;
        let step_ceiling = STEP_BUDGET * 4 + hay.len() as u64 * per_byte;
        s.insn_ceiling = INSN_BUDGET * 4 + hay.len() as u64 * per_byte;
        (s.total_steps, s.total_insns) = (0, 0);
        s.search_start = at;
        s.atoms.resize(self.atoms, 0);
        let mut pos = at;
        if self.unicode && self.min_len > 0 {
            while pos < hay.len() && hay[pos] & 0xC0 == 0x80 && inside_scalar(hay, pos) {
                pos += 1;
            }
        }
        loop {
            if let Some(start) = &self.start
                && !(self.anchored || self.anchored_search)
            {
                match hay[pos..].iter().position(|b| start[*b as usize]) {
                    Some(k) => pos += k,
                    None => return Ok(None),
                }
            }
            if hay.len() - pos < self.min_len {
                return Ok(None);
            }
            (s.steps, s.insns) = (0, 0);
            s.trail.clear();
            s.choices.clear();
            s.caps.clear();
            s.caps.resize((self.captures + 1) * 2, None);
            s.open.clear();
            s.open.resize(self.captures + 1, None);
            s.loops.clear();
            s.loops.resize(self.loops, None);
            s.caps[0] = Some(pos);
            match self.run(hay, 0, pos, None, s, 0) {
                Out::Matched => return Ok(Some(take(s))),
                Out::Over => return Err(LimitExceeded),
                Out::NoMatch => {}
            }
            s.total_steps += s.steps;
            s.total_insns += s.insns;
            if s.total_steps >= step_ceiling || s.total_insns >= s.insn_ceiling {
                return Err(LimitExceeded);
            }
            if pos >= hay.len() || self.anchored || self.anchored_search {
                return Ok(None);
            }
            pos += if self.unicode && hay[pos] >= 128 {
                decode(hay, pos).map_or(1, |d| d.1)
            } else {
                1
            };
        }
    }

    fn unwind(s: &mut Scratch, to: usize) {
        while s.trail.len() > to {
            let (kind, i, old) = s.trail.pop().unwrap();
            match kind {
                Slot::Cap => s.caps[i] = old,
                Slot::Open => s.open[i] = old,
                Slot::Loop => s.loops[i] = old,
            }
        }
    }

    fn look(&self, hay: &[u8], sub: &Sub, pos: usize, s: &mut Scratch, depth: usize) -> Out {
        if depth >= 250 {
            return Out::NoMatch;
        }
        let positive = matches!(sub.kind, LookKind::PosAhead | LookKind::PosBehind);
        let mark = s.trail.len();
        let mut found = false;
        if matches!(sub.kind, LookKind::PosAhead | LookKind::NegAhead) {
            match self.run(hay, sub.arms[0].0, pos, None, s, depth + 1) {
                Out::Over => return Out::Over,
                r => found = r == Out::Matched,
            }
            if !found {
                Self::unwind(s, mark);
            }
        } else {
            // Candidate starts, nearest first.
            let mut starts = vec![pos];
            let mut cur = pos;
            while (starts.len() as u64) <= sub.max && cur > 0 {
                cur = if sub.byte_units {
                    cur - 1
                } else {
                    match prev_scalar(hay, cur) {
                        Some(p) => p,
                        None => break,
                    }
                };
                starts.push(cur);
            }
            let avail = starts.len() as u64 - 1;
            'arms: for &(entry, min, max) in &sub.arms {
                if avail < min {
                    continue;
                }
                for w in (min..=avail.min(max)).rev() {
                    match self.run(hay, entry, starts[w as usize], Some(pos), s, depth + 1) {
                        Out::Over => return Out::Over,
                        Out::Matched => {
                            found = true;
                            break 'arms;
                        }
                        Out::NoMatch => Self::unwind(s, mark),
                    }
                }
            }
        }
        if found && !positive {
            Self::unwind(s, mark);
        }
        if found == positive {
            Out::Matched
        } else {
            Out::NoMatch
        }
    }

    fn save(s: &mut Scratch, slot: Slot, i: usize, v: Option<usize>, live: bool) -> bool {
        let cell = match slot {
            Slot::Cap => &mut s.caps[i],
            Slot::Open => &mut s.open[i],
            Slot::Loop => &mut s.loops[i],
        };
        let old = std::mem::replace(cell, v);
        if live {
            if s.trail.len() >= MAX_TRAIL {
                return false;
            }
            s.trail.push((slot, i, old));
        }
        true
    }

    /// Charges `units` scanned units; false when a budget is spent.
    fn charge(s: &mut Scratch, units: u64, live: bool) -> bool {
        if live {
            s.steps += units / UNIT;
            s.steps < STEP_BUDGET
        } else {
            s.total_insns += units;
            s.total_insns < s.insn_ceiling
        }
    }

    fn run(
        &self,
        hay: &[u8],
        entry: usize,
        start: usize,
        target: Option<usize>,
        s: &mut Scratch,
        depth: usize,
    ) -> Out {
        let base = s.choices.len();
        let (mut pc, mut pos) = (entry, start);
        macro_rules! over {
            () => {{
                s.choices.truncate(base);
                return Out::Over;
            }};
        }
        loop {
            s.insns += 1;
            if s.insns >= INSN_BUDGET {
                over!();
            }
            let live = s.choices.len() > base || depth > 0;
            let trail_live = !s.choices.is_empty() || depth > 0;
            let ok = match &self.ops[pc] {
                Op::Lit(l) => {
                    let hit = hay[pos..].starts_with(l);
                    if hit {
                        pos += l.len();
                    }
                    hit
                }
                Op::Set(id) => {
                    let w = self.sets[*id].next(hay, pos);
                    pos += w;
                    w > 0
                }
                Op::Rep {
                    set,
                    min,
                    max,
                    lazy,
                    possessive,
                } => {
                    let class = &self.sets[*set];
                    let want = if *lazy { *min } else { *max };
                    let (mut n, mut floor) = (0u64, pos);
                    while n < want {
                        let w = class.next(hay, pos);
                        if w == 0 {
                            break;
                        }
                        pos += w;
                        n += 1;
                        if n == *min {
                            floor = pos;
                        }
                    }
                    if !Self::charge(s, n, live) {
                        over!();
                    }
                    if n < *min {
                        false
                    } else {
                        let retry = if *lazy {
                            Retry::More {
                                set: *set,
                                left: max.saturating_sub(*min),
                            }
                        } else {
                            Retry::Back {
                                floor,
                                bytes: class.byte_units,
                            }
                        };
                        if *lazy || (!possessive && n > *min) {
                            let c = Choice {
                                pc: pc + 1,
                                trail: s.trail.len(),
                                pos,
                                retry,
                            };
                            if let Some(c) = self.next_choice(hay, c) {
                                s.choices.push(c);
                            }
                        }
                        true
                    }
                }
                Op::Anchor(a) => check_anchor(*a, hay, pos, s.search_start),
                Op::Word { set, unicode, kind } => {
                    word_bound(&self.sets[*set], *unicode, *kind, hay, pos)
                }
                Op::Not { set, unicode } => {
                    let class = &self.sets[*set];
                    let empty = class.wide.is_empty() && !class.ascii.contains(&true);
                    if *unicode && !empty && pos < hay.len() && decode(hay, pos).is_none() {
                        false
                    } else {
                        class.next(hay, pos) == 0
                    }
                }
                Op::Jump(to) => {
                    pc = *to;
                    continue;
                }
                Op::Split(first, second) => {
                    if s.steps >= STEP_BUDGET {
                        over!();
                    }
                    s.steps += 1;
                    s.choices.push(Choice {
                        pc: *second,
                        trail: s.trail.len(),
                        pos,
                        retry: Retry::No,
                    });
                    pc = *first;
                    continue;
                }
                Op::Keep => {
                    if !Self::save(s, Slot::Cap, 0, Some(pos), trail_live) {
                        over!();
                    }
                    true
                }
                Op::Open(g) => {
                    if !Self::save(s, Slot::Open, *g, Some(pos), trail_live) {
                        over!();
                    }
                    true
                }
                Op::Close(g) => {
                    let lo = s.open[*g];
                    if !Self::save(s, Slot::Cap, g * 2, lo, trail_live)
                        || !Self::save(s, Slot::Cap, g * 2 + 1, Some(pos), trail_live)
                    {
                        over!();
                    }
                    true
                }
                Op::LoopEnter(slot) => {
                    if !Self::save(s, Slot::Loop, *slot, Some(pos), trail_live) {
                        over!();
                    }
                    true
                }
                Op::LoopCheck { slot, exit } => {
                    if s.loops[*slot] == Some(pos) {
                        pc = *exit;
                        continue;
                    }
                    true
                }
                Op::AtomSave(slot) => {
                    s.atoms[*slot] = s.choices.len();
                    true
                }
                Op::AtomCut(slot) => {
                    let cut = s.atoms[*slot];
                    s.choices.truncate(cut);
                    true
                }
                Op::Backref {
                    group,
                    icase,
                    unicode,
                } => match (s.caps[group * 2], s.caps[group * 2 + 1]) {
                    (Some(lo), Some(hi)) if lo <= hi => {
                        s.insns += (hi - lo) as u64;
                        if live && !Self::charge(s, (hi - lo) as u64, true) {
                            over!();
                        }
                        match backref(hay, lo, hi, pos, *icase, *unicode) {
                            Some(end) => {
                                pos = end;
                                true
                            }
                            None => false,
                        }
                    }
                    _ => false,
                },
                Op::Look(id) => {
                    if s.steps >= STEP_BUDGET {
                        over!();
                    }
                    s.steps += 1;
                    match self.look(hay, &self.subs[*id], pos, s, depth) {
                        Out::Over => over!(),
                        r => r == Out::Matched,
                    }
                }
                Op::Grapheme { raw } => match grapheme(hay, pos, *raw) {
                    Some(end) => {
                        s.insns += (end - pos) as u64;
                        pos = end;
                        true
                    }
                    None => false,
                },
                Op::AtTarget => {
                    if target == Some(pos) {
                        s.choices.truncate(base);
                        return Out::Matched;
                    }
                    false
                }
                Op::Match => {
                    if depth == 0 {
                        s.caps[1] = Some(pos);
                    }
                    s.choices.truncate(base);
                    return Out::Matched;
                }
            };
            if ok {
                pc += 1;
                continue;
            }
            if s.choices.len() == base {
                return Out::NoMatch;
            }
            if s.steps >= STEP_BUDGET {
                over!();
            }
            s.steps += 1;
            let c = s.choices.pop().unwrap();
            Self::unwind(s, c.trail);
            if let Some(next) = self.next_choice(hay, c) {
                s.choices.push(next);
            }
            (pc, pos) = (c.pc, c.pos);
        }
    }

    /// The choice left after resuming `c`, for repetitions that can still give or take a unit.
    fn next_choice(&self, hay: &[u8], c: Choice) -> Option<Choice> {
        let (pos, retry) = match c.retry {
            Retry::No => return None,
            Retry::Back { floor, bytes } => {
                if c.pos <= floor {
                    return None;
                }
                let pos = if bytes || hay[c.pos - 1] < 128 {
                    c.pos - 1
                } else {
                    prev_scalar(hay, c.pos)?
                };
                if pos < floor {
                    return None;
                }
                (pos, c.retry)
            }
            Retry::More { set, left } => {
                let w = self.sets[set].next(hay, c.pos);
                if left == 0 || w == 0 {
                    return None;
                }
                (
                    c.pos + w,
                    Retry::More {
                        set,
                        left: left - 1,
                    },
                )
            }
        };
        Some(Choice { pos, retry, ..c })
    }
}

/// Whether `pos` is a continuation byte of a well-formed scalar.
fn inside_scalar(hay: &[u8], pos: usize) -> bool {
    (1..=3.min(pos)).any(|k| decode(hay, pos - k).is_some_and(|(_, w)| w > k))
}

fn check_anchor(a: Anchor, hay: &[u8], pos: usize, search_start: usize) -> bool {
    let before = pos.checked_sub(1).map(|i| hay[i]);
    let rest = &hay[pos..];
    match a {
        Anchor::StartText => pos == 0,
        Anchor::StartSearch => pos == search_start,
        Anchor::EndText => rest.is_empty(),
        Anchor::EndTextOptNl(false) => rest.is_empty() || rest == b"\n",
        Anchor::EndTextOptNl(true) => match rest {
            b"" | b"\r" | b"\r\n" => true,
            b"\n" => before != Some(b'\r'),
            _ => false,
        },
        Anchor::StartLine => before.is_none_or(|b| b == b'\n'),
        Anchor::EndLine => rest.first().is_none_or(|b| *b == b'\n'),
        Anchor::StartLineCrlf => match before {
            None | Some(b'\n') => true,
            Some(b'\r') => rest.first() != Some(&b'\n'),
            _ => false,
        },
        Anchor::EndLineCrlf => match rest.first() {
            None | Some(b'\r') => true,
            Some(b'\n') => before != Some(b'\r'),
            _ => false,
        },
    }
}

fn word_bound(class: &Class, unicode: bool, kind: Bound, hay: &[u8], pos: usize) -> bool {
    let side = |b: Option<u8>, scalar: Option<u32>| match b {
        None => (false, true),
        Some(b) if b < 128 => (class.ascii[b as usize], true),
        Some(_) if !unicode => (false, true),
        Some(_) => scalar.map_or((false, false), |c| (class.wide(c), true)),
    };
    let at = |p: usize| decode(hay, p).map(|d| d.0);
    let (left, lv) = side(
        pos.checked_sub(1).map(|i| hay[i]),
        prev_scalar(hay, pos).and_then(at),
    );
    let (right, rv) = side(hay.get(pos).copied(), at(pos));
    match kind {
        Bound::Boundary => left != right,
        Bound::NotBoundary => (lv || rv) && left == right,
        Bound::Start => !left && right,
        Bound::End => left && !right,
        Bound::StartHalf => lv && !left,
        Bound::EndHalf => rv && !right,
    }
}

fn backref(
    hay: &[u8],
    lo: usize,
    hi: usize,
    pos: usize,
    icase: bool,
    unicode: bool,
) -> Option<usize> {
    let want = &hay[lo..hi];
    if !icase || !unicode {
        let got = hay.get(pos..pos + want.len())?;
        let same = if icase {
            got.eq_ignore_ascii_case(want)
        } else {
            got == want
        };
        return same.then_some(pos + want.len());
    }
    let (mut a, mut b) = (lo, pos);
    while a < hi {
        let ((c1, w1), (c2, w2)) = (decode(hay, a)?, decode(hay, b)?);
        if a + w1 > hi || (c1 != c2 && !Set::one(c1).fold_unicode().contains(c2)) {
            return None;
        }
        a += w1;
        b += w2;
    }
    Some(b)
}

fn grapheme(hay: &[u8], pos: usize, raw: bool) -> Option<usize> {
    let rest = hay.get(pos..).filter(|r| !r.is_empty())?;
    if rest.starts_with(b"\r\n") {
        return Some(pos + 2);
    }
    if raw {
        return Some(pos + 1);
    }
    decode(hay, pos)?;
    // Stop at the first ill-formed byte so a cluster never swallows it.
    let valid = rest.utf8_chunks().next().map_or("", |c| c.valid());
    let len = valid.as_bytes().graphemes().next().map_or(1, str::len);
    Some(pos + len)
}
