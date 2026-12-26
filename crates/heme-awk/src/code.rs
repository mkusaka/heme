//! Register bytecode.
//!
//! There are two register banks per frame: `F` holds unboxed numbers and `V` holds values.
//! Every operand is a typed reference (`Opd`) to a register, a global, a constant or a
//! field of the current record. Instructions read operands in place, so `print $1, x` or
//! `a[$2] += $3` copy no strings, and arithmetic on registers never looks at a value tag.

use crate::ast::{ArithOp, Func, Incr, Redir, RelOp, Special};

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
    /// Evaluated for its effects only.
    Unused,
}

/// Result register for an instruction whose result is not wanted.
pub const NONE: u32 = u32::MAX;

/// `d` is a number register unless noted. Branch targets are labels until the code is
/// finished, then instruction positions.
#[derive(Clone, Copy, Debug)]
pub enum Op {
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

pub struct SubMeta {
    pub global: bool,
    pub pat: Opd,
    pub repl: Opd,
    pub target: Place,
}

pub enum Sep {
    Fs,
    Dyn(Opd),
    /// Regex literal, by index.
    Lit(u32),
}

pub struct SplitMeta {
    pub src: Opd,
    pub arr: Arr,
    pub sep: Sep,
}

pub struct GetlineMeta {
    pub target: Option<Place>,
    pub source: Option<Opd>,
    pub pipe: bool,
}

pub struct CallMeta {
    pub func: u32,
    pub args: Vec<Arg>,
}

#[derive(Clone, Default)]
pub struct Section {
    pub entry: usize,
    /// Register counts, parameters included.
    pub values: usize,
    pub nums: usize,
    pub params: usize,
    /// Parameters that are arrays use array slots.
    pub has_arrays: bool,
}

pub enum Const {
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
    /// Source text of the regex literals.
    pub regexes: Vec<Vec<u8>>,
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
    /// The only rule is `/literal/`: other records can be skipped.
    pub only_literal: Option<u32>,
}

impl Program {
    pub fn argv(&self) -> Arr {
        Arr::shared(self.globals.len() as u32)
    }

    pub fn environ(&self) -> Arr {
        Arr::shared(self.globals.len() as u32 + 1)
    }
}
