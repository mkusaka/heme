//! Pike VM over characters, for the patterns `regex-automata` cannot express: `(?!X)` and
//! possessive repeats.
use crate::matcher::{Span, shape};
use crate::pattern::{Part, contains};
use regex_automata::util::look::{Look, LookMatcher};
use regex_syntax::hir::ClassUnicode;

enum Op {
    Symbol(ClassUnicode),
    Look(Look),
    Not {
        set: ClassUnicode,
        strict: bool,
    },
    /// Tries the first target before the second.
    Split(usize, usize),
    Jump(usize),
    Save(usize),
    Match,
}

pub struct Pike {
    ops: Vec<Op>,
    slots: usize,
    longest: bool,
    looks: LookMatcher,
    /// Which bytes can begin a match; `None` when an empty match is possible.
    first: Option<Box<[bool; 256]>>,
}

fn first_bytes(root: &Part) -> Option<Box<[bool; 256]>> {
    let (set, empty, _) = shape(root);
    if empty {
        return None;
    }
    let mut t = Box::new([false; 256]);
    for r in set.iter() {
        let (lo, hi) = (r.start() as usize, r.end() as usize);
        t[lo.min(128)..(hi + 1).min(128)].fill(true);
        if hi >= 128 {
            t[128..].fill(true);
        }
    }
    Some(t)
}

/// Decodes the character at `at`: `None` for an ill-formed byte.
pub fn decode(hay: &[u8], at: usize) -> (Option<char>, usize) {
    let b = hay[at];
    if b.is_ascii() {
        return (Some(char::from(b)), 1);
    }
    let end = hay.len().min(at + 4);
    let s = &hay[at..end];
    let valid = match std::str::from_utf8(s) {
        Ok(s) => s,
        Err(e) => std::str::from_utf8(&s[..e.valid_up_to()]).unwrap(),
    };
    match valid.chars().next() {
        Some(c) => (Some(c), c.len_utf8()),
        None => (None, 1),
    }
}

#[derive(Default)]
struct Threads {
    /// Program counters in priority order, with their slots stored back to back.
    list: Vec<usize>,
    slots: Vec<Option<usize>>,
    seen: Vec<bool>,
}

impl Threads {
    fn clear(&mut self) {
        self.list.clear();
        self.slots.clear();
        self.seen.fill(false);
    }
}

enum Step {
    Go(usize),
    Restore(usize, Option<usize>),
}

impl Pike {
    pub fn new(root: &Part, groups: usize, longest: bool) -> Self {
        let mut p = Self {
            ops: vec![],
            slots: 2 * (groups + 1),
            longest,
            looks: LookMatcher::new(),
            first: first_bytes(root),
        };
        p.emit(root);
        p.ops.push(Op::Match);
        p
    }

    fn emit(&mut self, part: &Part) {
        match part {
            Part::Nothing => {}
            Part::Symbol(s) => self.ops.push(Op::Symbol(s.clone())),
            Part::Look(l) => self.ops.push(Op::Look(convert(*l))),
            Part::Not { set, strict } => self.ops.push(Op::Not {
                set: set.clone(),
                strict: *strict,
            }),
            Part::Series(v) => v.iter().for_each(|x| self.emit(x)),
            Part::Capture { index, body } => {
                self.ops.push(Op::Save(2 * index));
                self.emit(body);
                self.ops.push(Op::Save(2 * index + 1));
            }
            Part::Choice(v) => {
                let mut ends = vec![];
                let (last, init) = v.split_last().unwrap();
                for x in init {
                    let split = self.reserve();
                    self.emit(x);
                    ends.push(self.reserve());
                    self.ops[split] = Op::Split(split + 1, self.ops.len());
                }
                self.emit(last);
                for e in ends {
                    self.ops[e] = Op::Jump(self.ops.len());
                }
            }
            Part::Repeat {
                body,
                min,
                max,
                lazy,
                possessive,
            } => {
                let fork = |stay, leave| {
                    if *lazy {
                        Op::Split(leave, stay)
                    } else {
                        Op::Split(stay, leave)
                    }
                };
                match max {
                    None => {
                        // The last required copy is the loop body, so a nullable body keeps
                        // the captures of its last real iteration.
                        for _ in 1..*min {
                            self.emit(body);
                        }
                        let skip = (*min == 0).then(|| self.reserve());
                        let head = self.ops.len();
                        self.emit(body);
                        let end = self.ops.len();
                        self.ops.push(fork(head, end + 1));
                        if let Some(s) = skip {
                            self.ops[s] = fork(s + 1, end + 1);
                        }
                    }
                    Some(max) => {
                        for _ in 0..*min {
                            self.emit(body);
                        }
                        let mut splits = vec![];
                        for _ in *min..*max {
                            splits.push(self.reserve());
                            self.emit(body);
                        }
                        for s in splits {
                            self.ops[s] = fork(s + 1, self.ops.len());
                        }
                    }
                }
                if *possessive
                    && *max != Some(0)
                    && let Part::Symbol(set) = &**body
                {
                    self.ops.push(Op::Not {
                        set: set.clone(),
                        strict: false,
                    });
                }
            }
        }
    }

    fn reserve(&mut self) -> usize {
        self.ops.push(Op::Match);
        self.ops.len() - 1
    }

    /// Follows every zero-width step from `pc` and queues the threads that wait for a character.
    fn add(&self, to: &mut Threads, slots: &mut [Option<usize>], pc: usize, hay: &[u8], at: usize) {
        let mut stack = vec![Step::Go(pc)];
        while let Some(step) = stack.pop() {
            let mut pc = match step {
                Step::Go(pc) => pc,
                Step::Restore(slot, old) => {
                    slots[slot] = old;
                    continue;
                }
            };
            while !std::mem::replace(&mut to.seen[pc], true) {
                match &self.ops[pc] {
                    Op::Symbol(_) | Op::Match => {
                        to.list.push(pc);
                        to.slots.extend_from_slice(slots);
                        break;
                    }
                    Op::Jump(t) => pc = *t,
                    Op::Split(a, b) => {
                        stack.push(Step::Go(*b));
                        pc = *a;
                    }
                    Op::Save(s) => {
                        stack.push(Step::Restore(*s, slots[*s]));
                        slots[*s] = Some(at);
                        pc += 1;
                    }
                    Op::Look(l) => {
                        if !self.looks.matches(*l, hay, at) {
                            break;
                        }
                        pc += 1;
                    }
                    Op::Not { set, strict } => {
                        if at < hay.len() {
                            match decode(hay, at).0 {
                                Some(c) if contains(set, c) => break,
                                None if *strict => break,
                                _ => {}
                            }
                        }
                        pc += 1;
                    }
                }
            }
        }
    }

    /// The leftmost match at or after `from`: by priority, or the longest one.
    pub fn search(&self, hay: &[u8], from: usize) -> Option<Vec<Option<Span>>> {
        let mut now = Threads {
            seen: vec![false; self.ops.len()],
            ..Threads::default()
        };
        let mut next = Threads {
            seen: vec![false; self.ops.len()],
            ..Threads::default()
        };
        let mut best: Option<Vec<Option<usize>>> = None;
        let mut at = from;
        loop {
            if best.is_none()
                && now.list.is_empty()
                && let Some(t) = &self.first
            {
                at += hay[at..].iter().position(|b| t[usize::from(*b)])?;
            }
            if best.is_none() {
                let mut slots = vec![None; self.slots];
                slots[0] = Some(at);
                self.add(&mut now, &mut slots, 0, hay, at);
            } else if now.list.is_empty() {
                break;
            }
            let (c, width) = if at < hay.len() {
                decode(hay, at)
            } else {
                (None, 1)
            };
            next.clear();
            for (i, &pc) in now.list.iter().enumerate() {
                let slots = &mut now.slots[i * self.slots..(i + 1) * self.slots];
                match &self.ops[pc] {
                    Op::Match => {
                        if best.as_ref().is_none_or(|b| slots[0] <= b[0]) {
                            let mut s = slots.to_vec();
                            s[1] = Some(at);
                            best = Some(s);
                        }
                        if !self.longest {
                            break;
                        }
                    }
                    Op::Symbol(set) => {
                        // A later start can no longer win.
                        let late = best.as_ref().is_some_and(|b| slots[0] > b[0]);
                        if !late && c.is_some_and(|c| contains(set, c)) {
                            self.add(&mut next, slots, pc + 1, hay, at + width);
                        }
                    }
                    _ => unreachable!("only waiting threads are queued"),
                }
            }
            if at >= hay.len() {
                break;
            }
            std::mem::swap(&mut now, &mut next);
            at += width;
        }
        best.map(|s| {
            s.chunks(2)
                .map(|p| {
                    Some(Span {
                        lo: p[0]?,
                        hi: p[1]?,
                    })
                })
                .collect()
        })
    }
}

fn convert(l: regex_syntax::hir::Look) -> Look {
    // The two crates number their assertions alike.
    Look::from_repr(l.as_repr()).unwrap()
}
