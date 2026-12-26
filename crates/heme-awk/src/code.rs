//! Register bytecode.
//!
//! There are two register banks per frame: `F` holds unboxed numbers and `V` holds values.
//! Every operand is a typed reference (`Opd`) to a register, a global, a constant or a
//! field of the current record. Instructions read operands in place, so `print $1, x` or
//! `a[$2] += $3` copy no strings, and arithmetic on registers never looks at a value tag.

use crate::ast::{ArithOp, Func, Incr, Redir, RelOp, Special};
use crate::prefilter::Prefilter;

/// A typed operand: three tag bits and a 29-bit index.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opd(pub u32);

const SHIFT: u32 = 29;
pub const INDEX_LIMIT: usize = 1 << SHIFT;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tag {
    /// Value register. Parameters come first, then temporaries.
    V,
    /// Number register.
    F,
    Global,
    Const,
    /// Field with a constant number.
    Field,
    /// Field whose checked number is in a number register.
    FieldAt,
    /// Regex literal; only valid as a pattern.
    Regex,
}

impl Opd {
    /// No operand; never evaluated.
    pub const NONE: Opd = Opd(u32::MAX);

    pub fn new(tag: Tag, i: u32) -> Opd {
        Opd((tag as u32) << SHIFT | i)
    }

    pub fn tag(self) -> Tag {
        match self.0 >> SHIFT {
            0 => Tag::V,
            1 => Tag::F,
            2 => Tag::Global,
            3 => Tag::Const,
            4 => Tag::Field,
            5 => Tag::FieldAt,
            _ => Tag::Regex,
        }
    }

    pub fn index(self) -> usize {
        (self.0 & ((1 << SHIFT) - 1)) as usize
    }
}

/// An array: a program-wide one by number, or a parameter slot of the current frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arr(u32);

const LOCAL: u32 = 1 << 31;

impl Arr {
    pub fn shared(i: u32) -> Arr {
        Arr(i)
    }

    pub fn local(slot: u32) -> Arr {
        Arr(slot | LOCAL)
    }

    /// `Ok` with the number of a program-wide array, or `Err` with a parameter slot.
    pub fn split(self) -> Result<usize, usize> {
        let i = (self.0 & !LOCAL) as usize;
        if self.0 & LOCAL == 0 { Ok(i) } else { Err(i) }
    }
}

// Four instructions per cache line.
const _: () = assert!(size_of::<Op>() == 16);

/// An assignable place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// `V` register or global.
    Var(Opd),
    Special(Special),
    /// Field number.
    Field(Opd),
    Elem(Arr, Opd),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arg {
    Val(Opd),
    Arr(Arr),
    /// A name that is an array or a scalar depending on what the program does: its value
    /// and the array it would be.
    Open(Opd, Arr),
    /// Evaluated for its effects only.
    Unused,
}

/// Result register for an instruction whose result is not wanted.
pub const NONE: u32 = u32::MAX;

/// `d` is a number register unless noted. Branch targets are labels until the code is
/// finished, then instruction positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// A branch target; only present until registers are assigned.
    Label {
        t: u32,
    },
    /// Tries to run the loop that starts here in number registers only.
    NumLoop {
        id: u32,
    },
    /// Does what it can of the loop over fields or elements that starts here.
    ItemLoop {
        id: u32,
    },
    /// End of BEGIN, the main rules or END.
    End,
    Arith {
        op: ArithOp,
        d: u32,
        a: Opd,
        b: Opd,
    },
    Neg {
        d: u32,
        a: Opd,
    },
    /// Numeric value of an operand.
    ToNum {
        d: u32,
        a: Opd,
    },
    Not {
        d: u32,
        a: Opd,
    },
    Cmp {
        op: RelOp,
        d: u32,
        a: Opd,
        b: Opd,
    },
    Jmp {
        t: u32,
    },
    /// Jumps when the operand's truth equals `want`.
    JTrue {
        want: bool,
        a: Opd,
        t: u32,
    },
    JCmp {
        op: RelOp,
        want: bool,
        a: Opd,
        b: Opd,
        t: u32,
    },
    /// Checks a field number and leaves it in `d` for a `FieldAt` operand.
    FieldNo {
        d: u32,
        a: Opd,
    },
    /// Copies into a variable (`V` register or global).
    Set {
        to: Opd,
        a: Opd,
    },
    /// Moves out of a temporary `V` register.
    Move {
        to: Opd,
        from: u32,
    },
    SetSpecial {
        sv: Special,
        a: Opd,
    },
    SetField {
        k: Opd,
        a: Opd,
    },
    /// `to op= b` on a variable.
    Aug {
        op: ArithOp,
        to: Opd,
        b: Opd,
        d: u32,
    },
    Incr {
        how: Incr,
        to: Opd,
        d: u32,
    },
    IncrField {
        how: Incr,
        k: Opd,
        d: u32,
    },
    /// Special variable as a value; `d` is a `V` register.
    Special {
        sv: Special,
        d: u32,
    },
    SpecialNum {
        sv: Special,
        d: u32,
    },
    /// Array element as a value; `d` is a `V` register.
    Get {
        d: u32,
        arr: Arr,
        k: Opd,
    },
    GetNum {
        d: u32,
        arr: Arr,
        k: Opd,
    },
    Put {
        arr: Arr,
        k: Opd,
        a: Opd,
    },
    AugElem {
        op: ArithOp,
        arr: Arr,
        k: Opd,
        b: Opd,
    },
    IncrElem {
        how: Incr,
        arr: Arr,
        k: Opd,
        d: u32,
    },
    In {
        d: u32,
        arr: Arr,
        k: Opd,
    },
    Delete {
        arr: Arr,
        k: Opd,
    },
    Clear {
        arr: Arr,
    },
    Count {
        d: u32,
        arr: Arr,
    },
    IterStart {
        arr: Arr,
    },
    /// Makes an open name a scalar or fails.
    UseScalar {
        v: Opd,
        arr: Arr,
    },
    /// Makes an open name an array or fails.
    UseArray {
        v: Opd,
        arr: Arr,
    },
    /// Whether an open name is an array by now.
    IsArray {
        d: u32,
        arr: Arr,
    },
    /// Stores the next key in a variable or jumps.
    IterNext {
        to: Opd,
        t: u32,
    },
    IterEnd,
    Match {
        neg: bool,
        d: u32,
        a: Opd,
        pat: Opd,
    },
    /// Concatenates `args[at..at + n]`; `d` is a `V` register.
    Concat {
        d: u32,
        at: u32,
        n: u32,
    },
    /// Joins subscripts with `SUBSEP`; `d` is a `V` register.
    Join {
        d: u32,
        at: u32,
        n: u32,
    },
    /// Appends to a string variable in place.
    Append {
        to: Opd,
        at: u32,
        n: u32,
    },
    /// Prints `args[at..at + n]`, or the record when `n` is 0.
    Print {
        redir: Redir,
        at: u32,
        n: u32,
        target: Opd,
    },
    Printf {
        redir: Redir,
        /// Followed by `ORS`, as in `print sprintf(...)`.
        ln: bool,
        at: u32,
        n: u32,
        target: Opd,
    },
    /// `d` is a `V` register.
    Sprintf {
        d: u32,
        at: u32,
        n: u32,
    },
    /// Numeric builtins.
    Num {
        f: Func,
        d: u32,
        at: u32,
        n: u32,
    },
    /// String builtins; `d` is a `V` register.
    Text {
        f: Func,
        d: u32,
        at: u32,
        n: u32,
    },
    MatchPos {
        d: u32,
        a: Opd,
        pat: Opd,
    },
    Sub {
        d: u32,
        meta: u32,
    },
    Split {
        d: u32,
        meta: u32,
    },
    Getline {
        d: u32,
        meta: u32,
    },
    /// `d` is a `V` register.
    Call {
        d: u32,
        meta: u32,
    },
    Return {
        a: Opd,
    },
    Next,
    NextFile,
    Exit {
        a: Opd,
    },
    /// Exits with the status set earlier.
    ExitSame,
    /// Tests or sets the state of a range pattern.
    JRange {
        id: u32,
        t: u32,
    },
    SetRange {
        id: u32,
        on: bool,
    },
}

#[derive(Clone)]
pub struct SubMeta {
    pub global: bool,
    pub pat: Opd,
    pub repl: Opd,
    pub target: Place,
}

#[derive(Clone)]
pub enum Sep {
    Fs,
    Dyn(Opd),
    /// Regex literal, by index.
    Lit(u32),
}

#[derive(Clone)]
pub struct SplitMeta {
    pub src: Opd,
    pub arr: Arr,
    pub sep: Sep,
}

#[derive(Clone)]
pub struct GetlineMeta {
    pub target: Option<Place>,
    pub source: Option<Opd>,
    pub pipe: bool,
}

#[derive(Clone)]
pub struct CallMeta {
    pub func: u32,
    pub args: Vec<Arg>,
}

/// One instruction of a numeric loop. Operands are registers of the loop.
#[derive(Clone, Copy, Debug, PartialEq)]
// Dispatch reads the tag of the next instruction, so both must be cheap to find.
#[repr(u8, align(8))]
pub enum NumOp {
    Add {
        d: u8,
        a: u8,
        b: u8,
    },
    Sub {
        d: u8,
        a: u8,
        b: u8,
    },
    Mul {
        d: u8,
        a: u8,
        b: u8,
    },
    Div {
        d: u8,
        a: u8,
        b: u8,
    },
    Mod {
        d: u8,
        a: u8,
        b: u8,
    },
    Neg {
        d: u8,
        a: u8,
    },
    Mov {
        d: u8,
        a: u8,
    },
    Not {
        d: u8,
        a: u8,
    },
    Cmp {
        op: RelOp,
        d: u8,
        a: u8,
        b: u8,
    },
    Jmp {
        t: u16,
    },
    JTrue {
        want: bool,
        a: u8,
        t: u16,
    },
    /// Jumps when the comparison holds, or, for the second of each pair, when it does not.
    JLt {
        a: u8,
        b: u8,
        t: u16,
    },
    JNotLt {
        a: u8,
        b: u8,
        t: u16,
    },
    JLe {
        a: u8,
        b: u8,
        t: u16,
    },
    JNotLe {
        a: u8,
        b: u8,
        t: u16,
    },
    JEq {
        a: u8,
        b: u8,
        t: u16,
    },
    JNe {
        a: u8,
        b: u8,
        t: u16,
    },
    /// Leaves the loop through one of its exits.
    Exit {
        i: u16,
    },
}

/// Registers of a numeric loop.
pub const LOOP_REGS: usize = 32;

/// A loop that only computes with numbers. It runs on registers of its own. `i64` arithmetic
/// is used for sums of integers, where it is faster; the results are the same.
#[derive(Default)]
pub struct NumLoop {
    pub code: Vec<NumOp>,
    pub consts: Vec<(u8, f64)>,
    /// Variables read at the start.
    pub loads: Vec<(u8, Opd)>,
    /// Loads that must hold a number, because storing or copying an unset variable as 0
    /// would be visible.
    pub strict: u32,
    /// Variables written at the end.
    pub stores: Vec<(u8, Opd)>,
    /// Where each exit leads.
    pub exits: Vec<u32>,
    /// No constant is fractional and nothing multiplies or divides.
    pub integers: bool,
}

/// The body of an `ItemLoop`. Arrays are program-wide ones.
#[derive(Clone, Copy, Debug)]
pub enum Items {
    /// `a[$i] += x`
    CountFields(usize, f64),
    /// `a[tolower($i)] += x`, or `toupper` when true.
    CountCase(usize, f64, bool),
    /// `s += $i`
    SumFields(Opd),
    /// `b[a[i]] += x`
    CountElems(usize, usize, f64),
    /// `b[i] += length(a[i])`
    SumLengths(usize, usize),
}

/// `for (; var <= limit; var++)` around one of a few bodies.
pub struct ItemLoop {
    pub var: Opd,
    pub limit: Opd,
    /// 1 if the limit itself is excluded.
    pub below: usize,
    pub body: Items,
    /// Where to go on after the last round.
    pub exit: u32,
}

#[derive(Clone, Default)]
pub struct Section {
    pub entry: usize,
    /// Position of the final `End`.
    pub end: usize,
    /// Register counts, parameters included.
    pub values: usize,
    pub nums: usize,
    pub params: usize,
    /// Parameters that are arrays use array slots.
    pub has_arrays: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Uninit,
    Num(f64),
    Str(Vec<u8>),
}

#[derive(Default)]
pub struct Program {
    pub code: Vec<Op>,
    pub args: Vec<Opd>,
    pub consts: Vec<Const>,
    pub subs: Vec<SubMeta>,
    pub splits: Vec<SplitMeta>,
    pub getlines: Vec<GetlineMeta>,
    pub calls: Vec<CallMeta>,
    pub loops: Vec<NumLoop>,
    pub items: Vec<ItemLoop>,
    /// Source text of the regex literals.
    pub regexes: Vec<Vec<u8>>,
    /// Their estimated size when compiled.
    pub regex_bytes: usize,
    pub begin: Option<Section>,
    pub main: Option<Section>,
    pub end: Option<Section>,
    pub funcs: Vec<Section>,
    pub func_names: Vec<String>,
    /// Global names and whether each is an array. Array numbers follow this list, with
    /// ARGV and ENVIRON after it.
    pub globals: Vec<(String, bool)>,
    pub ranges: usize,
    pub uses_environ: bool,
    /// END, or a function it might call, looks at the last record.
    pub end_uses_record: bool,
    /// Highest field number the program uses, so that one scan finds all of them.
    pub last_field: usize,
    /// The only field the program reads, if it also never asks for the number of fields or
    /// assigns to them.
    pub only_field: Option<usize>,
    /// The program mentions `NR` or `FNR`, so skipped records must be counted.
    pub uses_nr: bool,
    /// Text without which a record cannot matter to the main rules.
    pub prefilter: Prefilter,
    /// Where the only rule continues after its condition, if passing the prefilter already
    /// means that the condition holds.
    pub exact_body: Option<usize>,
}

/// How an instruction uses a register or variable.
pub enum Use<'a> {
    Read(&'a mut Opd),
    /// Assigns a variable.
    Write(&'a mut Opd),
    /// Reads and assigns a variable.
    Update(&'a mut Opd),
    /// Defines a number register.
    DefF(&'a mut u32),
    /// Defines a value register.
    DefV(&'a mut u32),
    /// Empties a value register.
    Take(&'a mut u32),
}

fn place_uses(p: &mut Place, update: bool, f: &mut impl FnMut(Use)) {
    match p {
        Place::Var(o) if update => f(Use::Update(o)),
        Place::Var(o) => f(Use::Write(o)),
        Place::Special(_) => {}
        Place::Field(k) | Place::Elem(_, k) => f(Use::Read(k)),
    }
}

impl Op {
    pub fn target(&mut self) -> Option<&mut u32> {
        match self {
            Op::Jmp { t }
            | Op::JTrue { t, .. }
            | Op::JCmp { t, .. }
            | Op::IterNext { t, .. }
            | Op::JRange { t, .. } => Some(t),
            _ => None,
        }
    }

    /// The operand list or metadata an instruction refers to is never shared, so all of
    /// it may be changed through the visitor.
    pub fn uses(&mut self, p: &mut Program, f: &mut impl FnMut(Use)) {
        let list = |p: &mut Program, at: u32, n: u32, f: &mut dyn FnMut(Use)| {
            for o in &mut p.args[at as usize..(at + n) as usize] {
                f(Use::Read(o));
            }
        };
        let def = |d: &mut u32, f: &mut dyn FnMut(Use)| {
            if *d != NONE {
                f(Use::DefF(d));
            }
        };
        match self {
            Op::Label { .. }
            | Op::NumLoop { .. }
            | Op::ItemLoop { .. }
            | Op::End
            | Op::Jmp { .. }
            | Op::Clear { .. }
            | Op::IterStart { .. }
            | Op::IterEnd
            | Op::Next
            | Op::NextFile
            | Op::ExitSame
            | Op::JRange { .. }
            | Op::SetRange { .. } => {}
            Op::Arith { d, a, b, .. } | Op::Cmp { d, a, b, .. } => {
                f(Use::Read(a));
                f(Use::Read(b));
                f(Use::DefF(d));
            }
            Op::IsArray { d, .. } => f(Use::DefF(d)),
            Op::Neg { d, a } | Op::ToNum { d, a } | Op::Not { d, a } | Op::FieldNo { d, a } => {
                f(Use::Read(a));
                f(Use::DefF(d));
            }
            Op::JTrue { a, .. }
            | Op::SetSpecial { a, .. }
            | Op::Exit { a }
            | Op::UseScalar { v: a, .. }
            | Op::UseArray { v: a, .. } => f(Use::Read(a)),
            Op::Return { a } => {
                if *a != Opd::NONE {
                    f(Use::Read(a));
                }
            }
            Op::JCmp { a, b, .. } => {
                f(Use::Read(a));
                f(Use::Read(b));
            }
            Op::Set { to, a } => {
                f(Use::Read(a));
                f(Use::Write(to));
            }
            Op::Move { to, from } => {
                f(Use::Take(from));
                f(Use::Write(to));
            }
            Op::SetField { k, a } => {
                f(Use::Read(k));
                f(Use::Read(a));
            }
            Op::Aug { to, b, d, .. } => {
                f(Use::Read(b));
                f(Use::Update(to));
                def(d, f);
            }
            Op::Incr { to, d, .. } => {
                f(Use::Update(to));
                def(d, f);
            }
            Op::IncrField { k, d, .. } | Op::IncrElem { k, d, .. } => {
                f(Use::Read(k));
                def(d, f);
            }
            Op::Special { d, .. } => f(Use::DefV(d)),
            Op::SpecialNum { d, .. } | Op::Count { d, .. } => f(Use::DefF(d)),
            Op::Get { d, k, .. } => {
                f(Use::Read(k));
                f(Use::DefV(d));
            }
            Op::GetNum { d, k, .. } | Op::In { d, k, .. } => {
                f(Use::Read(k));
                f(Use::DefF(d));
            }
            Op::Put { k, a, .. } | Op::AugElem { k, b: a, .. } => {
                f(Use::Read(k));
                f(Use::Read(a));
            }
            Op::Delete { k, .. } => f(Use::Read(k)),
            Op::IterNext { to, .. } => f(Use::Write(to)),
            Op::Match { d, a, pat, .. } | Op::MatchPos { d, a, pat } => {
                f(Use::Read(a));
                f(Use::Read(pat));
                f(Use::DefF(d));
            }
            Op::Concat { d, at, n }
            | Op::Join { d, at, n }
            | Op::Sprintf { d, at, n }
            | Op::Text { d, at, n, .. } => {
                list(p, *at, *n, f);
                f(Use::DefV(d));
            }
            Op::Append { to, at, n } => {
                list(p, *at, *n, f);
                f(Use::Update(to));
            }
            Op::Num { d, at, n, .. } => {
                list(p, *at, *n, f);
                f(Use::DefF(d));
            }
            Op::Print { at, n, target, .. } | Op::Printf { at, n, target, .. } => {
                list(p, *at, *n, f);
                if *target != Opd::NONE {
                    f(Use::Read(target));
                }
            }
            Op::Sub { d, meta } => {
                let m = &mut p.subs[*meta as usize];
                f(Use::Read(&mut m.pat));
                f(Use::Read(&mut m.repl));
                place_uses(&mut m.target, true, f);
                f(Use::DefF(d));
            }
            Op::Split { d, meta } => {
                let m = &mut p.splits[*meta as usize];
                f(Use::Read(&mut m.src));
                if let Sep::Dyn(o) = &mut m.sep {
                    f(Use::Read(o));
                }
                f(Use::DefF(d));
            }
            Op::Getline { d, meta } => {
                let m = &mut p.getlines[*meta as usize];
                m.source.iter_mut().for_each(|o| f(Use::Read(o)));
                if let Some(t) = &mut m.target {
                    // Nothing is stored at the end of the input.
                    place_uses(t, true, f);
                }
                f(Use::DefF(d));
            }
            Op::Call { d, meta } => {
                for a in &mut p.calls[*meta as usize].args {
                    if let Arg::Val(o) | Arg::Open(o, _) = a {
                        f(Use::Read(o));
                    }
                }
                f(Use::DefV(d));
            }
        }
    }

    /// Calls `f` for each array the instruction names.
    pub fn arrays(&mut self, p: &mut Program, f: &mut impl FnMut(&mut Arr)) {
        match self {
            Op::Get { arr, .. }
            | Op::GetNum { arr, .. }
            | Op::Put { arr, .. }
            | Op::AugElem { arr, .. }
            | Op::IncrElem { arr, .. }
            | Op::In { arr, .. }
            | Op::Delete { arr, .. }
            | Op::Clear { arr }
            | Op::Count { arr, .. }
            | Op::IterStart { arr }
            | Op::UseScalar { arr, .. }
            | Op::UseArray { arr, .. }
            | Op::IsArray { arr, .. } => f(arr),
            Op::Sub { meta, .. } => {
                if let Place::Elem(arr, _) = &mut p.subs[*meta as usize].target {
                    f(arr);
                }
            }
            Op::Split { meta, .. } => f(&mut p.splits[*meta as usize].arr),
            Op::Getline { meta, .. } => {
                if let Some(Place::Elem(arr, _)) = &mut p.getlines[*meta as usize].target {
                    f(arr);
                }
            }
            Op::Call { meta, .. } => {
                for a in &mut p.calls[*meta as usize].args {
                    if let Arg::Arr(arr) | Arg::Open(_, arr) = a {
                        f(arr);
                    }
                }
            }
            _ => {}
        }
    }

    /// A copy with an operand list or metadata of its own.
    pub fn duplicate(&self, p: &mut Program) -> Op {
        let mut op = *self;
        match &mut op {
            Op::Concat { at, n, .. }
            | Op::Join { at, n, .. }
            | Op::Append { at, n, .. }
            | Op::Print { at, n, .. }
            | Op::Printf { at, n, .. }
            | Op::Sprintf { at, n, .. }
            | Op::Num { at, n, .. }
            | Op::Text { at, n, .. } => {
                let from = *at as usize;
                *at = p.args.len() as u32;
                p.args.extend_from_within(from..from + *n as usize);
            }
            Op::Sub { meta, .. } => {
                p.subs.push(p.subs[*meta as usize].clone());
                *meta = p.subs.len() as u32 - 1;
            }
            Op::Split { meta, .. } => {
                p.splits.push(p.splits[*meta as usize].clone());
                *meta = p.splits.len() as u32 - 1;
            }
            Op::Getline { meta, .. } => {
                p.getlines.push(p.getlines[*meta as usize].clone());
                *meta = p.getlines.len() as u32 - 1;
            }
            Op::Call { meta, .. } => {
                p.calls.push(p.calls[*meta as usize].clone());
                *meta = p.calls.len() as u32 - 1;
            }
            _ => {}
        }
        op
    }
}

impl Program {
    pub fn argv(&self) -> Arr {
        Arr::shared(self.globals.len() as u32)
    }

    pub fn environ(&self) -> Arr {
        Arr::shared(self.globals.len() as u32 + 1)
    }
}
