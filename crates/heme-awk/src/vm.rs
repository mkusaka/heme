//! The interpreter.

use std::rc::Rc;

use crate::array::{Array, Iter, Key, Role};
use crate::ast::{ArithOp, Func, Incr, Redir, RelOp, Special};
use crate::bstr::{REUSE_CAP, Str};
use crate::code::*;
use crate::format::{self, MAX_STR, Plan, TOO_LONG};
use crate::input::{Reader, Source};
use crate::lexer::is_name;
use crate::num;
use crate::record::{MAX_FIELD, Record, Split};
use crate::regex::{self, Regex};
use crate::scan;
use crate::streams::{BUF, Streams, write_stderr};
use crate::sys;
use crate::utf;
use crate::value::{Pair, Side, Value, View, pair};

#[cfg(test)]
#[path = "tests/vm.rs"]
pub mod ported;

mod item_loop;
mod num_loop;
mod stream;
use stream::{Hit, Passed, Shape};

const MAX_CALLS: usize = 100_000;

#[derive(Debug)]
pub struct Fail {
    pub msg: String,
    /// The operation is forbidden by `-safe`.
    pub safe: bool,
}

impl Fail {
    pub fn new(msg: impl Into<String>) -> Fail {
        Fail {
            msg: msg.into(),
            safe: false,
        }
    }
}

type Res<T> = Result<T, Fail>;

pub fn regex_fail(e: regex::Error) -> Fail {
    Fail::new(match e {
        regex::Error::Invalid(m) => m,
        regex::Error::TooDeep => "regular expression too deeply nested".into(),
        regex::Error::TooBig => "regular expression cache budget exceeded".into(),
    })
}

#[derive(PartialEq)]
enum Flow {
    Done,
    NextFile,
    /// `exit`, or standard output is gone.
    Stop,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Begin,
    Main,
    End,
}

struct Frame {
    pc: usize,
    d: u32,
    vb: usize,
    fb: usize,
    ab: usize,
    vtop: usize,
    ftop: usize,
    iters: usize,
}

/// Space for the text of one number.
#[derive(Default)]
struct NumBuf {
    small: [u8; 24],
    big: Vec<u8>,
}

/// Everything operands refer to. Separate from arrays and output so that a borrowed
/// operand can be used while those change.
struct Ctx {
    v: Vec<Value>,
    vb: usize,
    f: Vec<f64>,
    fb: usize,
    globals: Vec<Value>,
    consts: Vec<Value>,
    rec: Record,
    rdr: Reader,
    ofs: Vec<u8>,
    convfmt: Vec<u8>,
    utf8: bool,
}

impl Ctx {
    fn field_index(&self, o: Opd) -> Option<usize> {
        match o.tag() {
            Tag::Field => Some(o.index()),
            Tag::FieldAt => Some(self.f[self.fb + o.index()] as usize),
            _ => None,
        }
    }

    /// Makes a field operand readable. Must run before `view` on it.
    #[inline]
    fn prep(&mut self, o: Opd) {
        if let Some(k) = self.field_index(o) {
            self.rec
                .prepare(k, self.rdr.data(), &self.ofs, &self.convfmt);
        }
    }

    fn view(&self, o: Opd) -> View<'_> {
        match o.tag() {
            Tag::V => View::from(&self.v[self.vb + o.index()]),
            Tag::F => View::Num(self.f[self.fb + o.index()]),
            Tag::Global => View::from(&self.globals[o.index()]),
            Tag::Const => View::from(&self.consts[o.index()]),
            Tag::Field => self.rec.view(o.index(), self.rdr.data()),
            Tag::FieldAt => {
                let k = self.f[self.fb + o.index()] as usize;
                self.rec.view(k, self.rdr.data())
            }
            Tag::Regex => unreachable!("patterns are handled by their instructions"),
        }
    }

    /// The operand as a number, when no conversion is needed.
    #[inline(always)]
    fn plain_num(&self, o: Opd) -> Option<f64> {
        let v = match o.tag() {
            Tag::F => return Some(self.f[self.fb + o.index()]),
            Tag::V => &self.v[self.vb + o.index()],
            Tag::Global => &self.globals[o.index()],
            Tag::Const => &self.consts[o.index()],
            Tag::Field | Tag::FieldAt | Tag::Regex => return None,
        };
        match v {
            Value::Num(x) => Some(*x),
            _ => None,
        }
    }

    #[inline(always)]
    fn num(&mut self, o: Opd) -> f64 {
        match self.plain_num(o) {
            Some(x) => x,
            None => self.convert_num(o),
        }
    }

    #[inline(never)]
    fn convert_num(&mut self, o: Opd) -> f64 {
        self.prep(o);
        match self.view(o) {
            View::Uninit => 0.0,
            View::Num(x) => x,
            View::Str(s) | View::Input(s) => num::to_num(s),
        }
    }

    fn truthy(&mut self, o: Opd) -> bool {
        match self.plain_num(o) {
            Some(x) => x != 0.0,
            None => {
                self.prep(o);
                self.view(o).truthy()
            }
        }
    }

    fn value(&mut self, o: Opd) -> Value {
        self.prep(o);
        match o.tag() {
            Tag::V => self.v[self.vb + o.index()].clone(),
            Tag::Global => self.globals[o.index()].clone(),
            Tag::Const => self.consts[o.index()].clone(),
            _ => match self.view(o) {
                View::Uninit => Value::Uninit,
                View::Num(x) => Value::Num(x),
                View::Str(s) => Value::str(s),
                View::Input(s) => Value::input(s),
            },
        }
    }

    #[inline(always)]
    fn slot(&mut self, o: Opd) -> &mut Value {
        if o.tag() == Tag::Global {
            &mut self.globals[o.index()]
        } else {
            &mut self.v[self.vb + o.index()]
        }
    }

    fn set(&mut self, to: Opd, a: Opd) {
        if let Some(x) = self.plain_num(a) {
            *self.slot(to) = Value::Num(x);
            return;
        }
        if self.field_index(a).is_some() {
            self.prep(a);
            // Reuse the target's buffer: programs often copy a field per record.
            let mut old = std::mem::take(self.slot(to));
            match (self.view(a), &mut old) {
                (View::Input(s), Value::Input(buf)) => buf.assign(s),
                (View::Input(s), _) => old = Value::input(s),
                (View::Str(s), _) => old = Value::str(s),
                (View::Num(x), _) => old = Value::Num(x),
                (View::Uninit, _) => old = Value::Uninit,
            }
            *self.slot(to) = old;
            return;
        }
        let v = self.value(a);
        *self.slot(to) = v;
    }

    /// The text of a view. Numbers are written to `buf`.
    fn text<'a>(&self, v: View<'a>, buf: &'a mut NumBuf) -> &'a [u8] {
        match v {
            View::Uninit => &[],
            View::Str(s) | View::Input(s) => s,
            View::Num(x) => match num::as_int(x) {
                Some(i) => num::fmt_i64(i, &mut buf.small),
                None => {
                    buf.big.clear();
                    num::push_num(&mut buf.big, x, &self.convfmt, self.utf8);
                    &buf.big
                }
            },
        }
    }

    /// A subscript after `prep`.
    fn key<'a>(&'a self, o: Opd, buf: &'a mut NumBuf) -> Key<'a> {
        let v = match o.tag() {
            Tag::V => &self.v[self.vb + o.index()],
            Tag::Global => &self.globals[o.index()],
            Tag::Const => &self.consts[o.index()],
            _ => {
                return match self.view(o) {
                    View::Num(x) => match num::as_int(x) {
                        Some(i) => Key::Int(i),
                        None => Key::Text(self.text(View::Num(x), buf)),
                    },
                    v => Key::Text(self.text(v, buf)),
                };
            }
        };
        match v {
            Value::Str(s) | Value::Input(s) => Key::Text(s.as_bytes()),
            Value::Uninit => Key::Text(&[]),
            Value::Num(x) => match num::as_int(*x) {
                Some(i) => Key::Int(i),
                None => Key::Text(self.text(View::Num(*x), buf)),
            },
        }
    }

    #[inline(always)]
    fn compare(&mut self, op: RelOp, a: Opd, b: Opd) -> bool {
        match (self.plain_num(a), self.plain_num(b)) {
            (Some(x), Some(y)) => rel(op, &x, &y),
            _ => self.compare_views(op, a, b),
        }
    }

    #[inline(never)]
    fn compare_views(&mut self, op: RelOp, a: Opd, b: Opd) -> bool {
        self.prep(a);
        self.prep(b);
        match pair(self.view(a), self.view(b)) {
            Pair::Nums(x, y) => rel(op, &x, &y),
            Pair::Texts(a, b) => {
                let (mut ba, mut bb) = (NumBuf::default(), NumBuf::default());
                let a = self.side(a, &mut ba);
                let b = self.side(b, &mut bb);
                match op {
                    RelOp::Eq => a == b,
                    RelOp::Ne => a != b,
                    _ => rel(op, a, b),
                }
            }
        }
    }

    fn side<'a>(&self, s: Side<'a>, buf: &'a mut NumBuf) -> &'a [u8] {
        match s {
            Side::Text(s) => s,
            Side::Num(x) => self.text(View::Num(x), buf),
        }
    }

    /// Appends the text of a view, with `fmt` for numbers.
    fn push(&self, out: &mut Vec<u8>, v: View, fmt: &[u8]) {
        match v {
            View::Uninit => {}
            View::Num(x) => num::push_num(out, x, fmt, self.utf8),
            View::Str(s) | View::Input(s) => scan::append(out, s),
        }
    }

    fn append_text(&mut self, o: Opd, out: &mut Vec<u8>) {
        self.prep(o);
        self.push(out, self.view(o), &self.convfmt);
    }
}

#[inline(always)]
fn rel<T: PartialOrd + ?Sized>(op: RelOp, a: &T, b: &T) -> bool {
    match op {
        RelOp::Eq => a == b,
        RelOp::Ne => a != b,
        RelOp::Lt => a < b,
        RelOp::Le => a <= b,
        RelOp::Gt => a > b,
        RelOp::Ge => a >= b,
    }
}

#[inline(always)]
fn arith(op: ArithOp, a: f64, b: f64) -> Res<f64> {
    Ok(match op {
        ArithOp::Add => a + b,
        ArithOp::Sub => a - b,
        ArithOp::Mul => a * b,
        ArithOp::Div | ArithOp::Mod if b == 0.0 => return Err(zero_division(op)),
        ArithOp::Div => a / b,
        ArithOp::Mod => num::rem(a, b),
        ArithOp::Pow => num::pow(a, b),
    })
}

#[cold]
fn zero_division(op: ArithOp) -> Fail {
    Fail::new(if op == ArithOp::Div {
        "division by zero"
    } else {
        "division by zero attempted in %"
    })
}

/// Stores a number. The common case overwrites another number and drops nothing.
#[inline(always)]
fn put_num(slot: &mut Value, x: f64) {
    match slot {
        Value::Num(old) => *old = x,
        _ => *slot = Value::Num(x),
    }
}

/// Stores a string, reusing the buffer of an earlier one.
#[inline]
fn set_text(slot: &mut Value, s: &[u8]) {
    match slot {
        Value::Str(old) => old.assign(s),
        _ => *slot = Value::str(s),
    }
}

/// New value and expression result of an increment.
fn step(how: Incr, x: f64) -> (f64, f64) {
    match how {
        Incr::PreInc => (x + 1.0, x + 1.0),
        Incr::PreDec => (x - 1.0, x - 1.0),
        Incr::PostInc => (x + 1.0, x),
        Incr::PostDec => (x - 1.0, x),
    }
}

fn field_no(x: f64) -> Res<usize> {
    let i = num::to_i64(x);
    usize::try_from(i)
        .ok()
        .filter(|i| *i <= MAX_FIELD)
        .ok_or_else(|| Fail::new("trying to access out of range field"))
}

fn check_len(n: usize) -> Res<()> {
    if n > MAX_STR {
        return Err(Fail::new(TOO_LONG));
    }
    Ok(())
}

fn bool_num(b: bool) -> f64 {
    f64::from(u8::from(b))
}

/// A numeric special that remembers a non-numeric value assigned to it.
#[derive(Default)]
struct Counter<T> {
    n: T,
    text: Option<Value>,
}

impl<T: Copy> Counter<T> {
    fn set(&mut self, v: &Value, n: T) {
        self.n = n;
        self.text = (!matches!(v, Value::Num(_))).then(|| v.clone());
    }

    fn put(&mut self, n: T) {
        self.n = n;
        if self.text.is_some() {
            self.text = None;
        }
    }

    fn value(&self, n: f64) -> Value {
        self.text.clone().unwrap_or(Value::Num(n))
    }

    fn num(&self, n: f64) -> f64 {
        self.text.as_ref().map_or(n, Value::num)
    }
}

const NO_ARRAY: u32 = u32::MAX;
/// Set on array slots whose array belongs to the frame.
const OWNED: u32 = 1 << 31;

pub struct Options {
    pub posix: bool,
    pub utf8: bool,
    pub safe: bool,
}

pub struct Vm<'p> {
    prog: &'p Program,
    lits: &'p [Rc<Regex>],
    opt: Options,
    c: Ctx,
    /// Global arrays, then ARGV and ENVIRON, then arrays of function frames.
    arrs: Vec<Array>,
    free_arrs: Vec<u32>,
    slots: Vec<u32>,
    ab: usize,
    vtop: usize,
    ftop: usize,
    frames: Vec<Frame>,
    iters: Vec<(u32, Iter)>,
    streams: Streams,
    regexes: regex::Cache,
    const_plans: Vec<Option<Rc<Plan>>>,
    plans: format::Cache,
    /// How often in a row each numeric loop could not run.
    loop_failures: Vec<u8>,
    ranges: Vec<bool>,
    phase: Phase,
    exit: u8,
    rand: num::Rand,
    nr: Counter<i64>,
    fnr: Counter<i64>,
    /// Non-numeric value assigned to NF, until the record changes.
    nf_text: Option<Value>,
    rstart: Counter<f64>,
    rlength: Counter<f64>,
    argc: Counter<f64>,
    filename: Value,
    fs: Vec<u8>,
    rs: Vec<u8>,
    ors: Vec<u8>,
    ofmt: Vec<u8>,
    subsep: Vec<u8>,
    split: Split,
    split_stale: bool,
    scratch: Vec<u8>,
    spans: Vec<(usize, usize)>,
    next_arg: usize,
    opened_any: bool,
    /// Files named on the command line, the only ones `-safe` may read.
    allowed: Vec<Vec<u8>>,
}

impl<'p> Vm<'p> {
    pub fn new(prog: &'p Program, lits: &'p [Rc<Regex>], opt: Options) -> Vm<'p> {
        let n = prog.globals.len();
        let size = |f: fn(&Section) -> usize| {
            [&prog.begin, &prog.main, &prog.end]
                .into_iter()
                .flatten()
                .map(f)
                .max()
                .unwrap_or(0)
        };
        let (vtop, ftop) = (size(|s| s.values), size(|s| s.nums));
        let consts = prog.consts.iter().map(|c| match c {
            Const::Uninit => Value::Uninit,
            Const::Num(x) => Value::Num(*x),
            Const::Str(s) => Value::str(s),
        });
        let mut vm = Vm {
            prog,
            lits,
            c: Ctx {
                v: vec![Value::Uninit; vtop],
                vb: 0,
                f: vec![0.0; ftop],
                fb: 0,
                globals: vec![Value::Uninit; n],
                consts: consts.collect(),
                rec: Record::new(opt.utf8, prog.last_field, prog.only_field),
                rdr: Reader::new(Source::Closed),
                ofs: b" ".to_vec(),
                convfmt: b"%.6g".to_vec(),
                utf8: opt.utf8,
            },
            arrs: (0..n + 2).map(|_| Array::default()).collect(),
            free_arrs: vec![],
            slots: vec![],
            ab: 0,
            vtop,
            ftop,
            frames: vec![],
            iters: vec![],
            streams: Streams::new(opt.posix),
            regexes: regex::Cache::new(opt.utf8, opt.posix, prog.regex_bytes),
            const_plans: vec![None; prog.consts.len()],
            plans: format::Cache::new(),
            loop_failures: vec![0; prog.loops.len()],
            ranges: vec![false; prog.ranges],
            phase: Phase::Begin,
            exit: 0,
            rand: num::Rand::new(1),
            nr: Counter::default(),
            fnr: Counter::default(),
            nf_text: None,
            rstart: Counter::default(),
            rlength: Counter::default(),
            argc: Counter::default(),
            filename: Value::Str(Str::EMPTY),
            fs: b" ".to_vec(),
            rs: b"\n".to_vec(),
            ors: b"\n".to_vec(),
            ofmt: b"%.6g".to_vec(),
            subsep: b"\x1c".to_vec(),
            split: Split::Blanks,
            split_stale: false,
            scratch: vec![],
            spans: vec![],
            next_arg: 1,
            opened_any: false,
            allowed: vec![],
            opt,
        };
        if prog.uses_environ && !vm.opt.safe {
            use std::os::unix::ffi::OsStrExt;
            let id = vm.arr_id(prog.environ());
            for (k, v) in sys::vars() {
                let e = vm.arrs[id].entry(Key::Text(k.as_bytes()));
                if matches!(e, Value::Uninit) {
                    *e = Value::input(v.as_bytes());
                }
            }
        }
        vm
    }

    pub fn set_args(&mut self, name: &[u8], operands: Vec<Vec<u8>>) {
        let id = self.arr_id(self.prog.argv());
        *self.arrs[id].entry(Key::Int(0)) = Value::input(name);
        for (i, a) in operands.iter().enumerate() {
            *self.arrs[id].entry(Key::Int(i as i64 + 1)) = Value::input(a);
        }
        self.argc.put(operands.len() as f64 + 1.0);
        self.allowed = operands;
    }

    pub fn set_fs(&mut self, fs: &[u8]) {
        self.fs = fs.to_vec();
        self.split_stale = true;
    }

    /// Applies `name=text` from the command line.
    pub fn assign_arg(&mut self, name: &[u8], text: &[u8]) -> Res<()> {
        if text.contains(&b'\n') {
            return Err(Fail::new("newline in string"));
        }
        let name = std::str::from_utf8(name).expect("checked variable name");
        let is_array = |n: &str| Fail::new(format!("can't assign to {n}; it's an array name"));
        if name == "ARGV" || name == "ENVIRON" {
            return Err(is_array(name));
        }
        if self.prog.func_names.iter().any(|f| f == name) {
            return Err(Fail::new(format!(
                "can't assign to {name}; it's a function"
            )));
        }
        let v = Value::input(&utf::unescape(text, true));
        if let Some(sv) = Special::from_name(name) {
            return self.set_special(sv, v);
        }
        if let Some(i) = self.prog.globals.iter().position(|g| g.0 == name) {
            if self.prog.globals[i].1 {
                return Err(is_array(name));
            }
            self.c.globals[i] = v;
        }
        Ok(())
    }

    // ---- Special variables ----

    fn get_special(&mut self, sv: Special) -> Value {
        match sv {
            Special::Nf => match &self.nf_text {
                Some(v) => v.clone(),
                None => Value::Num(self.c.rec.nf(self.c.rdr.data()) as f64),
            },
            Special::Nr => self.nr.value(self.nr.n as f64),
            Special::Fnr => self.fnr.value(self.fnr.n as f64),
            Special::Rstart => self.rstart.value(self.rstart.n),
            Special::Rlength => self.rlength.value(self.rlength.n),
            Special::Argc => self.argc.value(self.argc.n),
            Special::Filename => self.filename.clone(),
            Special::Fs => Value::str(&self.fs),
            Special::Rs => Value::str(&self.rs),
            Special::Ofs => Value::str(&self.c.ofs),
            Special::Ors => Value::str(&self.ors),
            Special::Ofmt => Value::str(&self.ofmt),
            Special::Convfmt => Value::str(&self.c.convfmt),
            Special::Subsep => Value::str(&self.subsep),
        }
    }

    fn special_num(&mut self, sv: Special) -> f64 {
        match sv {
            Special::Nf if self.nf_text.is_none() => self.c.rec.nf(self.c.rdr.data()) as f64,
            Special::Nr => self.nr.num(self.nr.n as f64),
            Special::Fnr => self.fnr.num(self.fnr.n as f64),
            _ => self.get_special(sv).num(),
        }
    }

    fn set_special(&mut self, sv: Special, v: Value) -> Res<()> {
        let n = v.num();
        // Record counters are integers.
        let whole = num::to_i64(n);
        match sv {
            Special::Nf => {
                let t = n.trunc();
                if !(0.0..=MAX_FIELD as f64).contains(&t) {
                    return Err(Fail::new("NF set to negative or out of range value"));
                }
                self.c.rec.set_nf(t as usize, self.c.rdr.data());
                self.nf_text = (!matches!(v, Value::Num(_))).then_some(v);
                return Ok(());
            }
            Special::Nr => self.nr.set(&v, whole),
            Special::Fnr => self.fnr.set(&v, whole),
            Special::Rstart => self.rstart.set(&v, n),
            Special::Rlength => self.rlength.set(&v, n),
            Special::Argc => self.argc.set(&v, n),
            _ => {
                let mut buf = NumBuf::default();
                let text = self.c.text(View::from(&v), &mut buf).to_vec();
                if matches!(sv, Special::Ofs | Special::Convfmt) {
                    // A pending rebuild of $0 uses the old separator and format.
                    let c = &mut self.c;
                    c.rec.rebuild(c.rdr.data(), &c.ofs, &c.convfmt);
                }
                match sv {
                    Special::Fs => {
                        self.fs = text;
                        self.split_stale = true;
                    }
                    Special::Rs => {
                        self.split_stale |= self.rs.is_empty() != text.is_empty();
                        self.rs = text;
                    }
                    Special::Ofs => self.c.ofs = text,
                    Special::Ors => self.ors = text,
                    Special::Ofmt => self.ofmt = text,
                    Special::Convfmt => self.c.convfmt = text,
                    Special::Subsep => self.subsep = text,
                    _ => self.filename = Value::str(&text),
                }
            }
        }
        Ok(())
    }

    // ---- Records and fields ----

    fn sync_split(&mut self) -> Res<()> {
        if self.split_stale {
            self.split = Split::new(&self.fs, self.rs.is_empty(), &mut self.regexes)?;
            self.split_stale = false;
        }
        Ok(())
    }

    fn set_field(&mut self, k: usize, v: Value) -> Res<()> {
        self.nf_text = None;
        if k > 0 {
            self.c.rec.set_field(k, v, self.c.rdr.data());
            return Ok(());
        }
        self.sync_split()?;
        let mut buf = NumBuf::default();
        let mut text = std::mem::take(&mut self.scratch);
        text.clear();
        text.extend_from_slice(self.c.text(View::from(&v), &mut buf));
        self.c.rec.assign(&v, &mut text, &self.split);
        self.scratch = text;
        Ok(())
    }

    /// Resolves the field number of a place.
    fn place_field(&mut self, k: Opd) -> Res<usize> {
        match self.c.field_index(k) {
            Some(k) => Ok(k),
            None => field_no(self.c.num(k)),
        }
    }

    fn store(&mut self, p: Place, v: Value) -> Res<()> {
        match p {
            Place::Var(o) => *self.c.slot(o) = v,
            Place::Special(sv) => self.set_special(sv, v)?,
            Place::Field(k) => {
                let k = self.place_field(k)?;
                self.set_field(k, v)?;
            }
            Place::Elem(arr, k) => *self.elem(arr, k) = v,
        }
        Ok(())
    }

    fn open_next(&mut self) -> Res<bool> {
        self.c.rdr.reset(Source::Closed);
        let argv = self.arr_id(self.prog.argv());
        while (self.next_arg as f64) < self.argc.num(self.argc.n).trunc() {
            let i = self.next_arg;
            self.next_arg += 1;
            let Some(v) = self.arrs[argv].get(Key::Int(i as i64)) else {
                continue;
            };
            let mut buf = NumBuf::default();
            let arg = self.c.text(View::from(v), &mut buf).to_vec();
            if arg.is_empty() {
                continue;
            }
            if let Some(eq) = arg.iter().position(|b| *b == b'=')
                && is_name(&arg[..eq])
            {
                self.assign_arg(&arg[..eq], &arg[eq + 1..])?;
                continue;
            }
            let stdin = arg == b"-" || (!self.opt.posix && arg == b"/dev/stdin");
            if self.opt.safe && !stdin && !self.allowed.contains(&arg) {
                return Err(Fail {
                    msg: format!("opening {} is disabled in safe mode", utf::display(&arg)),
                    safe: true,
                });
            }
            self.opened_any = true;
            self.fnr.put(0);
            self.filename = Value::str(&arg);
            let src =
                if stdin {
                    Source::Stdin
                } else {
                    Source::File(sys::open(&arg).map_err(|_| {
                        Fail::new(format!("can't open file {}", utf::display(&arg)))
                    })?)
                };
            self.c.rdr.reset(src);
            return Ok(true);
        }
        if self.opened_any {
            return Ok(false);
        }
        self.opened_any = true;
        self.fnr.put(0);
        self.filename = Value::Str(Str::EMPTY);
        self.c.rdr.reset(Source::Stdin);
        Ok(true)
    }

    /// Reads the next main record as a range of the reader's buffer.
    fn read_main(&mut self) -> Res<Option<(usize, usize)>> {
        loop {
            if self.c.rdr.is_open() {
                if let [sep] = self.rs[..]
                    && let Some(r) = self.c.rdr.buffered(sep)
                {
                    return Ok(Some(r));
                }
                // Reading more moves the buffer under the current record.
                self.c.rec.detach(self.c.rdr.data());
                let next = self
                    .c
                    .rdr
                    .next(&self.rs, &mut self.regexes, self.opt.utf8)?;
                if next.is_some() {
                    return Ok(next);
                }
            }
            if !self.open_next()? {
                return Ok(None);
            }
        }
    }

    fn count_record(&mut self) {
        self.nr.put(self.nr.n.wrapping_add(1));
        self.fnr.put(self.fnr.n.wrapping_add(1));
    }

    fn next_record(&mut self) -> Res<bool> {
        self.sync_split()?;
        let Some(r) = self.read_main()? else {
            return Ok(false);
        };
        // An assignment on the command line can change FS between files.
        self.sync_split()?;
        self.c.rec.set_borrowed(r, &self.split);
        self.nf_text = None;
        self.count_record();
        Ok(true)
    }

    fn getline(&mut self, m: &GetlineMeta) -> Res<f64> {
        let Some(source) = m.source else {
            let Some(target) = m.target else {
                return self.next_record().map(bool_num);
            };
            let Some((lo, hi)) = self.read_main()? else {
                return Ok(0.0);
            };
            self.count_record();
            let v = Value::input(&self.c.rdr.data()[lo..hi]);
            self.store(target, v)?;
            return Ok(1.0);
        };
        let mut name = vec![];
        self.c.append_text(source, &mut name);
        let Some(i) = self.streams.input(&name, m.pipe)? else {
            return Ok(-1.0);
        };
        if m.target.is_none() {
            self.sync_split()?;
        }
        let rdr = &mut self.streams.inputs[i].reader;
        let r = match rdr.next(&self.rs, &mut self.regexes, self.opt.utf8) {
            Ok(r) => r,
            // Read errors are a result; a bad RS is a mistake in the program.
            Err(e) if e.msg.contains("regular expression") || e.msg.contains("limit") => {
                return Err(e);
            }
            Err(_) => return Ok(-1.0),
        };
        let Some((lo, hi)) = r else {
            return Ok(0.0);
        };
        let text = &rdr.data()[lo..hi];
        match m.target {
            Some(Place::Var(o)) => match self.c.slot(o) {
                Value::Input(s) => s.assign(text),
                v => *v = Value::input(text),
            },
            Some(t) => {
                let v = Value::input(text);
                self.store(t, v)?;
            }
            None => {
                self.scratch.clear();
                self.scratch.extend_from_slice(text);
                self.c.rec.set_owned(&mut self.scratch, &self.split, true);
                self.nf_text = None;
            }
        }
        Ok(1.0)
    }

    // ---- Arrays ----

    fn arr_id(&mut self, a: Arr) -> usize {
        match a.split() {
            Ok(i) => i,
            Err(slot) => {
                let at = self.ab + slot;
                if self.slots[at] == NO_ARRAY {
                    let id = self.free_arrs.pop().unwrap_or_else(|| {
                        self.arrs.push(Array::default());
                        self.arrs.len() as u32 - 1
                    });
                    self.slots[at] = id | OWNED;
                }
                (self.slots[at] & !OWNED) as usize
            }
        }
    }

    #[cold]
    fn use_scalar(&mut self, v: Opd, arr: Arr) -> Res<()> {
        let id = self.arr_id(arr);
        let unset = matches!(self.c.view(v), View::Uninit);
        if unset && self.arrs[id].role == Role::Array {
            return Err(Fail::new("attempt to use array in a scalar context"));
        }
        // What a parameter is used for does not bind the caller's variable, so it lets go
        // of the caller's array.
        if let Err(slot) = arr.split()
            && self.slots[self.ab + slot] & OWNED == 0
        {
            self.slots[self.ab + slot] = NO_ARRAY;
        }
        let id = self.arr_id(arr);
        self.arrs[id].role = Role::Scalar;
        Ok(())
    }

    #[cold]
    fn use_array(&mut self, v: Opd, arr: Arr) -> Res<()> {
        let id = self.arr_id(arr);
        let unset = matches!(self.c.view(v), View::Uninit);
        if !unset || self.arrs[id].role == Role::Scalar {
            return Err(Fail::new("attempt to use scalar in an array context"));
        }
        self.arrs[id].role = Role::Array;
        Ok(())
    }

    /// The element for a subscript operand, created if missing.
    #[inline]
    fn elem(&mut self, arr: Arr, k: Opd) -> &mut Value {
        let id = self.arr_id(arr);
        self.c.prep(k);
        let mut buf = NumBuf::default();
        let key = self.c.key(k, &mut buf);
        self.arrs[id].entry(key)
    }

    fn end_iters(&mut self, down_to: usize) {
        while self.iters.len() > down_to {
            if let Some((id, _)) = self.iters.pop() {
                self.arrs[id as usize].iter_end();
            }
        }
    }

    // ---- Calls ----

    fn call(&mut self, meta: &CallMeta, d: u32, pc: usize) -> Res<usize> {
        if self.frames.len() >= MAX_CALLS {
            return Err(Fail::new("function call nesting too deep"));
        }
        let prog = self.prog;
        let s = &prog.funcs[meta.func as usize];
        let (vb, fb, ab) = (self.vtop, self.ftop, self.slots.len());
        if self.c.v.len() < vb + s.values {
            self.c.v.resize(vb + s.values, Value::Uninit);
        }
        if self.c.f.len() < fb + s.nums {
            self.c.f.resize(fb + s.nums, 0.0);
        }
        if s.has_arrays {
            self.slots.resize(ab + s.params, NO_ARRAY);
        }
        for (i, a) in meta.args.iter().enumerate() {
            match *a {
                Arg::Val(o) => {
                    let v = self.c.value(o);
                    self.c.v[vb + i] = v;
                }
                Arg::Arr(a) if i < s.params => {
                    let id = self.arr_id(a) as u32;
                    self.slots[ab + i] = id;
                }
                Arg::Open(o, a) => {
                    let id = self.arr_id(a) as u32;
                    self.slots[ab + i] = id;
                    let v = self.c.value(o);
                    self.c.v[vb + i] = v;
                }
                Arg::Arr(_) | Arg::Unused => {}
            }
        }
        self.frames.push(Frame {
            pc,
            d,
            vb: self.c.vb,
            fb: self.c.fb,
            ab: self.ab,
            vtop: self.vtop,
            ftop: self.ftop,
            iters: self.iters.len(),
        });
        (self.c.vb, self.c.fb, self.ab) = (vb, fb, ab);
        (self.vtop, self.ftop) = (vb + s.values, fb + s.nums);
        Ok(s.entry)
    }

    /// Releases the innermost frame and returns it.
    fn pop_frame(&mut self) -> Option<Frame> {
        let f = self.frames.pop()?;
        self.end_iters(f.iters);
        // Later calls expect empty registers here.
        self.c.v[self.c.vb..self.vtop].fill(Value::Uninit);
        while self.slots.len() > self.ab {
            let s = self.slots.pop().unwrap_or(NO_ARRAY);
            if s != NO_ARRAY && s & OWNED != 0 {
                let id = s & !OWNED;
                self.arrs[id as usize].clear();
                self.arrs[id as usize].role = Role::Open;
                self.free_arrs.push(id);
            }
        }
        (self.c.vb, self.c.fb, self.ab) = (f.vb, f.fb, f.ab);
        (self.vtop, self.ftop) = (f.vtop, f.ftop);
        Some(f)
    }

    fn unwind(&mut self) {
        while self.pop_frame().is_some() {}
        self.end_iters(0);
    }

    // ---- Text operations ----

    fn regex(&mut self, p: Opd) -> Res<Rc<Regex>> {
        if p.tag() == Tag::Regex {
            return Ok(self.lits[p.index()].clone());
        }
        self.c.prep(p);
        let mut buf = NumBuf::default();
        let text = self.c.text(self.c.view(p), &mut buf);
        self.regexes.get(text, false).map_err(regex_fail)
    }

    fn matches(&mut self, a: Opd, p: Opd) -> Res<bool> {
        self.c.prep(a);
        let mut buf = NumBuf::default();
        if p.tag() == Tag::Regex {
            let text = self.c.text(self.c.view(a), &mut buf);
            return Ok(self.lits[p.index()].is_match(text));
        }
        let re = self.regex(p)?;
        Ok(re.is_match(self.c.text(self.c.view(a), &mut buf)))
    }

    fn match_pos(&mut self, a: Opd, p: Opd) -> Res<f64> {
        let re = self.regex(p)?;
        self.c.prep(a);
        let mut buf = NumBuf::default();
        let text = self.c.text(self.c.view(a), &mut buf);
        let (start, len) = match re.find(text) {
            None => (0.0, -1.0),
            Some(m) => {
                let chars = |s| utf::char_len(s, self.opt.utf8) as f64;
                (chars(&text[..m.start]) + 1.0, chars(&text[m.start..m.end]))
            }
        };
        self.rstart.put(start);
        self.rlength.put(len);
        Ok(start)
    }

    /// Joins operands into the scratch buffer.
    fn gather(&mut self, args: &[Opd], sep: bool) -> Res<()> {
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        for (i, o) in args.iter().enumerate() {
            if sep && i > 0 {
                out.extend_from_slice(&self.subsep);
            }
            self.c.append_text(*o, &mut out);
        }
        self.scratch = out;
        check_len(self.scratch.len())
    }

    /// Joins operands into a long string without a detour through the scratch buffer.
    /// Returns whether it did.
    fn concat_long(&mut self, d: u32, args: &[Opd]) -> Res<bool> {
        let mut n = 0;
        for o in args {
            self.c.prep(*o);
            if let View::Str(s) | View::Input(s) = self.c.view(*o) {
                n += s.len();
            }
        }
        if n <= REUSE_CAP {
            return Ok(false);
        }
        check_len(n)?;
        // An operand in the target register stays until it was copied.
        let to = Opd::new(Tag::V, d);
        let mut s = match args.contains(&to) {
            true => Str::EMPTY,
            false => match std::mem::take(self.c.slot(to)) {
                Value::Str(s) => s,
                _ => Str::EMPTY,
            },
        };
        s.restart(n);
        for o in args {
            let mut buf = NumBuf::default();
            s.push(self.c.text(self.c.view(*o), &mut buf));
        }
        let n = s.len();
        *self.c.slot(to) = Value::Str(s);
        check_len(n).map(|()| true)
    }

    fn append(&mut self, to: Opd, args: &[Opd]) -> Res<()> {
        // Take the string out so that appending finds a single owner.
        let mut s = match std::mem::take(self.c.slot(to)) {
            Value::Str(s) | Value::Input(s) => s,
            v => {
                let mut buf = NumBuf::default();
                Str::new(self.c.text(View::from(&v), &mut buf))
            }
        };
        let mut too_long = false;
        for o in args {
            self.c.prep(*o);
            let mut buf = NumBuf::default();
            let piece = self.c.text(self.c.view(*o), &mut buf);
            too_long |= s.len() + piece.len() > MAX_STR;
            if !too_long {
                s.push(piece);
            }
        }
        *self.c.slot(to) = Value::Str(s);
        check_len(if too_long { usize::MAX } else { 0 })
    }

    fn plan(&mut self, fmt: Opd) -> Res<Rc<Plan>> {
        let compile = |s: &[u8]| {
            check_len(s.len())?;
            format::compile(s).map(Rc::new).map_err(Fail::new)
        };
        if fmt.tag() == Tag::Const
            && let Some(p) = &self.const_plans[fmt.index()]
        {
            return Ok(p.clone());
        }
        self.c.prep(fmt);
        let mut buf = NumBuf::default();
        let text = self.c.text(self.c.view(fmt), &mut buf);
        if fmt.tag() == Tag::Const {
            let p = compile(text)?;
            self.const_plans[fmt.index()] = Some(p.clone());
            return Ok(p);
        }
        check_len(text.len())?;
        self.plans.get(text).map_err(Fail::new)
    }

    /// Appends `printf` output; the first operand is the format.
    fn printf(&mut self, args: &[Opd], out: &mut Vec<u8>) -> Res<()> {
        let plan = self.plan(args[0])?;
        let args = &args[1..];
        for o in args {
            self.c.prep(*o);
        }
        let get = |i: usize| match (self.c.view(args[i]), plan.args.get(i)) {
            (View::Num(x), _) => format::Arg::Num(x),
            (View::Uninit, _) => format::Arg::Str(&[]),
            // `%c` prints the character with that code for numeric-looking input.
            (v @ View::Input(s), Some(b'c')) => match v.is_numeric_looking() {
                Some(x) => format::Arg::Num(x),
                None => format::Arg::Str(s),
            },
            (View::Str(s) | View::Input(s), _) => format::Arg::Str(s),
        };
        let env = format::Env {
            convfmt: &self.c.convfmt,
            utf8: self.opt.utf8,
        };
        let mut small = [format::Arg::Num(0.0); 8];
        let many: Vec<format::Arg>;
        let vals = if args.len() <= small.len() {
            for (i, s) in small.iter_mut().enumerate().take(args.len()) {
                *s = get(i);
            }
            &small[..args.len()]
        } else {
            many = (0..args.len()).map(get).collect();
            &many
        };
        format::render(out, &plan, vals, env).map_err(Fail::new)
    }

    fn write_redirected(&mut self, how: Redir, target: Opd, text: &[u8]) -> Res<()> {
        let mut name = vec![];
        self.c.append_text(target, &mut name);
        self.streams.write(how, &name, text)
    }

    fn print(&mut self, redir: Redir, args: &[Opd], target: Opd) -> Res<()> {
        let direct = redir == Redir::None;
        let mut out = std::mem::take(if direct {
            &mut self.streams.out
        } else {
            &mut self.scratch
        });
        if !direct {
            out.clear();
        }
        let whole = [Opd::new(Tag::Field, 0)];
        let args = if args.is_empty() { &whole } else { args };
        for (i, o) in args.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(&self.c.ofs);
            }
            self.c.prep(*o);
            match self.c.view(*o) {
                View::Str(s) | View::Input(s) if direct && s.len() >= BUF => {
                    self.streams.out = out;
                    self.streams.put(s)?;
                    out = std::mem::take(&mut self.streams.out);
                }
                v => self.c.push(&mut out, v, &self.ofmt),
            }
        }
        out.extend_from_slice(&self.ors);
        if direct {
            self.streams.out = out;
            return self.streams.check_out();
        }
        let r = self.write_redirected(redir, target, &out);
        self.scratch = out;
        r
    }

    /// `ln` prints a finished string: nothing on failure, and `ORS` after it.
    fn print_formatted(&mut self, redir: Redir, ln: bool, args: &[Opd], target: Opd) -> Res<()> {
        let direct = redir == Redir::None;
        let mut out = std::mem::take(if direct {
            &mut self.streams.out
        } else {
            &mut self.scratch
        });
        if !direct {
            out.clear();
        }
        let start = out.len();
        let r = self.printf(args, &mut out);
        if ln {
            match r {
                Ok(()) => out.extend_from_slice(&self.ors),
                Err(_) => out.truncate(start),
            }
        }
        if direct {
            self.streams.out = out;
            r?;
            return self.streams.check_out();
        }
        let r = r.and_then(|()| self.write_redirected(redir, target, &out));
        self.scratch = out;
        r
    }

    fn substitute(&mut self, m: &SubMeta) -> Res<f64> {
        let re = self.regex(m.pat)?;
        let mut repl = vec![];
        self.c.append_text(m.repl, &mut repl);
        // A record that is still in the reader's buffer is written over the last one.
        let mut out = match (m.target, self.c.rec.idle()) {
            (Place::Field(_), Some(b)) if b.capacity() > self.scratch.capacity() => {
                std::mem::take(b)
            }
            _ => std::mem::take(&mut self.scratch),
        };
        out.clear();
        let mut buf = NumBuf::default();
        let posix = self.opt.posix;
        let mut run = |c: &Ctx, v: View| {
            let src = c.text(v, &mut buf);
            subst(&re, m.global, posix, &repl, src, &mut out, MAX_STR)
        };
        let mut field = None;
        let count = match m.target {
            Place::Var(o) => run(&self.c, self.c.view(o)),
            Place::Special(sv) => {
                let v = self.get_special(sv);
                run(&self.c, View::from(&v))
            }
            Place::Field(k) => {
                let k = self.place_field(k)?;
                field = Some(k);
                self.c.prep(Opd::new(Tag::Field, k as u32));
                run(&self.c, self.c.rec.view(k, self.c.rdr.data()))
            }
            Place::Elem(arr, k) => {
                let v = self.elem(arr, k).clone();
                run(&self.c, View::from(&v))
            }
        }?;
        if count > 0 {
            match (field, m.target) {
                (Some(0), _) => {
                    self.sync_split()?;
                    self.c.rec.set_owned(&mut out, &self.split, false);
                    self.nf_text = None;
                }
                (Some(k), _) => self.set_field(k, Value::str(&out))?,
                (None, Place::Var(o)) => match self.c.slot(o) {
                    Value::Str(s) => s.assign(&out),
                    v => *v = Value::str(&out),
                },
                (None, t) => self.store(t, Value::str(&out))?,
            }
        }
        // One long text must not hold on to its memory, except as a record.
        if out.capacity() <= REUSE_CAP {
            self.scratch = out;
        } else if let Some(b) = self.c.rec.idle() {
            *b = out;
        }
        Ok(count as f64)
    }

    fn split_text(&mut self, m: &SplitMeta) -> Res<f64> {
        let id = self.arr_id(m.arr);
        let split = match m.sep {
            Sep::Fs if self.rs.is_empty() => Split::new(&self.fs, false, &mut self.regexes)?,
            Sep::Fs => {
                self.sync_split()?;
                self.split.clone()
            }
            Sep::Lit(i) => {
                let i = i as usize;
                Split::literal(&self.prog.regexes[i], &self.lits[i])
            }
            Sep::Dyn(o) => {
                self.c.prep(o);
                let mut buf = NumBuf::default();
                let text = self.c.text(self.c.view(o), &mut buf);
                Split::new(text, false, &mut self.regexes)?
            }
        };
        self.c.prep(m.src);
        let mut buf = NumBuf::default();
        let text = self.c.text(self.c.view(m.src), &mut buf);
        split.all(text, self.opt.utf8, &mut self.spans);
        let pieces = self.spans.iter().map(|(lo, hi)| &text[*lo..*hi]);
        Ok(self.arrs[id].fill(pieces) as f64)
    }

    // ---- Builtins ----

    fn warn(msg: &str) {
        write_stderr(format!("hawk: warning: {msg}\n").as_bytes());
    }

    fn builtin(&mut self, f: Func, args: &[Opd]) -> Res<f64> {
        let name = |vm: &mut Self| {
            let mut s = vec![];
            if let Some(o) = args.first() {
                vm.c.append_text(*o, &mut s);
            }
            s
        };
        Ok(match f {
            Func::Atan2 => {
                let y = self.c.num(args[0]);
                heme_math::atan2(y, self.c.num(args[1]))
            }
            Func::Cos => heme_math::cos(self.c.num(args[0])),
            Func::Sin => heme_math::sin(self.c.num(args[0])),
            Func::Exp => {
                let x = self.c.num(args[0]);
                let r = heme_math::exp(x);
                if x.is_finite() && r.is_infinite() {
                    Self::warn("exp result out of range");
                }
                r
            }
            Func::Log => {
                let x = self.c.num(args[0]);
                if x <= 0.0 {
                    Self::warn("log argument out of domain");
                }
                heme_math::ln(x)
            }
            Func::Sqrt => self.c.num(args[0]).sqrt(),
            // Adding zero turns -0 into 0.
            Func::Int => self.c.num(args[0]).trunc() + 0.0,
            Func::Rand => self.rand.next(),
            Func::Srand => {
                let seed = match args.first() {
                    Some(o) => num::to_i64(self.c.num(*o)),
                    None => std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs() as i64),
                };
                let old = self.rand.seed;
                self.rand = num::Rand::new(seed);
                old as f64
            }
            Func::Index => {
                self.c.prep(args[0]);
                self.c.prep(args[1]);
                let (mut a, mut b) = (NumBuf::default(), NumBuf::default());
                let hay = self.c.text(self.c.view(args[0]), &mut a);
                let needle = self.c.text(self.c.view(args[1]), &mut b);
                utf::index(hay, needle, self.opt.utf8) as f64
            }
            Func::Length => {
                self.c.prep(args[0]);
                let mut buf = NumBuf::default();
                let text = self.c.text(self.c.view(args[0]), &mut buf);
                utf::char_len(text, self.opt.utf8) as f64
            }
            Func::System => {
                let cmd = name(self);
                f64::from(self.streams.system(&cmd)?)
            }
            Func::Close => {
                let s = name(self);
                f64::from(self.streams.close(&s))
            }
            Func::Fflush => {
                let s = name(self);
                f64::from(self.streams.fflush(&s))
            }
            _ => unreachable!("not a numeric builtin"),
        })
    }

    fn text_builtin(&mut self, f: Func, d: u32, args: &[Opd]) {
        let bounds = |vm: &mut Self, i: usize, default| {
            args.get(i).map_or(default, |o| num::to_i64(vm.c.num(*o)))
        };
        let (start, count) = if f == Func::Substr {
            (bounds(self, 1, 1), bounds(self, 2, i64::MAX))
        } else {
            (1, 0)
        };
        self.c.prep(args[0]);
        let mut buf = NumBuf::default();
        let text = self.c.text(self.c.view(args[0]), &mut buf);
        // The result may replace the operand, so it is taken out of the way first.
        let at = self.c.vb + d as usize;
        if f == Func::Substr {
            let text = utf::substr(text, start, count, self.opt.utf8);
            self.scratch.clear();
            self.scratch.extend_from_slice(text);
        } else {
            utf::map_case(text, f == Func::Toupper, self.opt.utf8, &mut self.scratch);
        }
        set_text(&mut self.c.v[at], &self.scratch);
    }

    // ---- Main loop ----

    fn exec(&mut self, entry: usize) -> Res<Flow> {
        let prog = self.prog;
        let code = &prog.code[..];
        let args = |at: u32, n: u32| &prog.args[at as usize..(at + n) as usize];
        let mut pc = entry;
        macro_rules! num_reg {
            ($d:expr) => {
                self.c.f[self.c.fb + $d as usize]
            };
        }
        macro_rules! val_reg {
            ($d:expr) => {
                self.c.v[self.c.vb + $d as usize]
            };
        }
        loop {
            let op = &code[pc];
            pc += 1;
            match *op {
                Op::End => return Ok(Flow::Done),
                Op::Label { .. } => unreachable!("labels are resolved"),
                Op::NumLoop { id } => {
                    if let Some(t) = self.num_loop(id)? {
                        pc = t;
                    }
                }
                Op::ItemLoop { id } => {
                    if self.item_loop(id) {
                        pc = prog.items[id as usize].exit as usize;
                    }
                }
                Op::Arith { op, d, a, b } => {
                    let x = self.c.num(a);
                    let y = self.c.num(b);
                    num_reg!(d) = arith(op, x, y)?;
                }
                Op::Neg { d, a } => num_reg!(d) = -self.c.num(a),
                Op::ToNum { d, a } => num_reg!(d) = self.c.num(a),
                Op::Not { d, a } => num_reg!(d) = bool_num(!self.c.truthy(a)),
                Op::Cmp { op, d, a, b } => num_reg!(d) = bool_num(self.c.compare(op, a, b)),
                Op::Jmp { t } => pc = t as usize,
                Op::JTrue { want, a, t } => {
                    if self.c.truthy(a) == want {
                        pc = t as usize;
                    }
                }
                Op::JCmp { op, want, a, b, t } => {
                    if self.c.compare(op, a, b) == want {
                        pc = t as usize;
                    }
                }
                Op::FieldNo { d, a } => {
                    let k = field_no(self.c.num(a))?;
                    num_reg!(d) = k as f64;
                }
                Op::Set { to, a } => self.c.set(to, a),
                Op::Move { to, from } => {
                    let v = std::mem::take(&mut val_reg!(from));
                    *self.c.slot(to) = v;
                }
                Op::SetSpecial { sv, a } => {
                    let v = self.c.value(a);
                    self.set_special(sv, v)?;
                }
                Op::SetField { k, a } => {
                    let k = self.place_field(k)?;
                    let v = self.c.value(a);
                    self.set_field(k, v)?;
                }
                Op::Aug { op, to, b, d } => {
                    let y = self.c.num(b);
                    let x = self.c.num(to);
                    let r = arith(op, x, y)?;
                    put_num(self.c.slot(to), r);
                    if d != NONE {
                        num_reg!(d) = r;
                    }
                }
                Op::Incr { how, to, d } => {
                    let (new, r) = step(how, self.c.num(to));
                    put_num(self.c.slot(to), new);
                    if d != NONE {
                        num_reg!(d) = r;
                    }
                }
                Op::IncrField { how, k, d } => {
                    let k = self.place_field(k)?;
                    let old = self.c.num(Opd::new(Tag::Field, k as u32));
                    let (new, r) = step(how, old);
                    self.set_field(k, Value::Num(new))?;
                    if d != NONE {
                        num_reg!(d) = r;
                    }
                }
                Op::Special { sv, d } => {
                    let v = self.get_special(sv);
                    val_reg!(d) = v;
                }
                Op::SpecialNum { sv, d } => num_reg!(d) = self.special_num(sv),
                Op::Get { d, arr, k } => {
                    let v = self.elem(arr, k).clone();
                    val_reg!(d) = v;
                }
                Op::GetNum { d, arr, k } => {
                    let x = self.elem(arr, k).num();
                    num_reg!(d) = x;
                }
                Op::Put { arr, k, a } => {
                    let v = self.c.value(a);
                    *self.elem(arr, k) = v;
                }
                Op::AugElem { op, arr, k, b } => {
                    let y = self.c.num(b);
                    let e = self.elem(arr, k);
                    let r = arith(op, e.num(), y)?;
                    put_num(e, r);
                }
                Op::IncrElem { how, arr, k, d } => {
                    let e = self.elem(arr, k);
                    let (new, r) = step(how, e.num());
                    put_num(e, new);
                    if d != NONE {
                        num_reg!(d) = r;
                    }
                }
                Op::In { d, arr, k } => {
                    let id = self.arr_id(arr);
                    self.c.prep(k);
                    let mut buf = NumBuf::default();
                    let hit = self.arrs[id].contains(self.c.key(k, &mut buf));
                    num_reg!(d) = bool_num(hit);
                }
                Op::Delete { arr, k } => {
                    let id = self.arr_id(arr);
                    self.c.prep(k);
                    let mut buf = NumBuf::default();
                    self.arrs[id].remove(self.c.key(k, &mut buf));
                }
                Op::Clear { arr } => {
                    let id = self.arr_id(arr);
                    self.arrs[id].clear();
                }
                Op::Count { d, arr } => {
                    let id = self.arr_id(arr);
                    num_reg!(d) = self.arrs[id].len() as f64;
                }
                Op::IterStart { arr } => {
                    let id = self.arr_id(arr);
                    let it = self.arrs[id].iter_start();
                    self.iters.push((id as u32, it));
                }
                Op::IterNext { to, t } => {
                    let (id, it) = self.iters.last_mut().expect("open iteration");
                    match self.arrs[*id as usize].iter_next(it) {
                        Some(k) => *self.c.slot(to) = Value::Str(k),
                        None => pc = t as usize,
                    }
                }
                Op::IterEnd => self.end_iters(self.iters.len() - 1),
                Op::Match { neg, d, a, pat } => {
                    let hit = self.matches(a, pat)?;
                    num_reg!(d) = bool_num(hit != neg);
                }
                Op::Concat { d, at, n } => {
                    if self.concat_long(d, args(at, n))? {
                        continue;
                    }
                    self.gather(args(at, n), false)?;
                    set_text(&mut val_reg!(d), &self.scratch);
                }
                Op::Join { d, at, n } => {
                    self.gather(args(at, n), true)?;
                    set_text(&mut val_reg!(d), &self.scratch);
                }
                Op::Append { to, at, n } => self.append(to, args(at, n))?,
                Op::Print {
                    redir,
                    at,
                    n,
                    target,
                } => {
                    self.print(redir, args(at, n), target)?;
                    if self.streams.epipe {
                        self.unwind();
                        return Ok(Flow::Stop);
                    }
                }
                Op::Printf {
                    redir,
                    ln,
                    at,
                    n,
                    target,
                } => {
                    self.print_formatted(redir, ln, args(at, n), target)?;
                    if self.streams.epipe {
                        self.unwind();
                        return Ok(Flow::Stop);
                    }
                }
                Op::Sprintf { d, at, n } => {
                    let mut out = std::mem::take(&mut self.scratch);
                    out.clear();
                    let r = self.printf(args(at, n), &mut out);
                    set_text(&mut val_reg!(d), &out);
                    self.scratch = out;
                    r?;
                }
                Op::Num { f, d, at, n } => {
                    let x = self.builtin(f, args(at, n))?;
                    num_reg!(d) = x;
                }
                Op::Text { f, d, at, n } => {
                    self.text_builtin(f, d, args(at, n));
                }
                Op::MatchPos { d, a, pat } => {
                    let x = self.match_pos(a, pat)?;
                    num_reg!(d) = x;
                }
                Op::Sub { d, meta } => {
                    let x = self.substitute(&prog.subs[meta as usize])?;
                    num_reg!(d) = x;
                }
                Op::Split { d, meta } => {
                    let x = self.split_text(&prog.splits[meta as usize])?;
                    num_reg!(d) = x;
                }
                Op::Getline { d, meta } => {
                    let x = self.getline(&prog.getlines[meta as usize])?;
                    num_reg!(d) = x;
                }
                Op::UseScalar { v, arr } => self.use_scalar(v, arr)?,
                Op::UseArray { v, arr } => self.use_array(v, arr)?,
                Op::IsArray { d, arr } => {
                    let id = self.arr_id(arr);
                    num_reg!(d) = bool_num(self.arrs[id].role == Role::Array);
                }
                Op::Call { d, meta } => pc = self.call(&prog.calls[meta as usize], d, pc)?,
                Op::Return { a } => {
                    let v = if a == Opd::NONE {
                        Value::Uninit
                    } else {
                        self.c.value(a)
                    };
                    let f = self.pop_frame().expect("return inside a function");
                    pc = f.pc;
                    val_reg!(f.d) = v;
                }
                Op::Next | Op::NextFile => {
                    let file = matches!(op, Op::NextFile);
                    let rule = match self.phase {
                        Phase::Begin => "a BEGIN",
                        Phase::End => "an END",
                        Phase::Main => {
                            self.unwind();
                            return Ok(if file { Flow::NextFile } else { Flow::Done });
                        }
                    };
                    let what = if file { "nextfile" } else { "next" };
                    return Err(Fail::new(format!("{what} is illegal inside {rule} rule")));
                }
                Op::Exit { a } => {
                    self.exit = num::to_i64(self.c.num(a)) as u8;
                    self.unwind();
                    return Ok(Flow::Stop);
                }
                Op::ExitSame => {
                    self.unwind();
                    return Ok(Flow::Stop);
                }
                Op::JRange { id, t } => {
                    if self.ranges[id as usize] {
                        pc = t as usize;
                    }
                }
                Op::SetRange { id, on } => self.ranges[id as usize] = on,
            }
        }
    }

    fn skipped(&mut self, n: usize) {
        if n > 0 {
            self.nr.put(self.nr.n.wrapping_add(n as i64));
            self.fnr.put(self.fnr.n.wrapping_add(n as i64));
        }
    }

    /// Runs the main rules over all input.
    fn main_rules(&mut self) -> Res<()> {
        let prog = self.prog;
        let Some(main) = &prog.main else {
            return self.drain();
        };
        let mut filter = self.filter();
        let shape = if filter.is_none() {
            self.shape()
        } else {
            Shape::None
        };
        loop {
            if self.run_shape(&shape)? {
                if self.streams.epipe {
                    return Ok(());
                }
                continue;
            }
            let mut hit = Hit::Unknown;
            if let Some(f) = &mut filter {
                hit = self.apply_filter(f)?;
                if self.streams.epipe {
                    return Ok(());
                }
            }
            if !self.next_record()? {
                return Ok(());
            }
            let mut entry = main.entry;
            let mut batch = matches!(shape, Shape::None);
            if let Some(f) = &mut filter {
                match self.check(f, hit) {
                    Passed::No => continue,
                    Passed::Unknown => batch = false,
                    // Searching has not paid off, so the rules just run for a while.
                    Passed::Skipped => {}
                    Passed::Yes => {
                        batch = false;
                        entry = prog.exact_body.unwrap_or(entry);
                    }
                }
            }
            let mut flow = self.exec(entry)?;
            if batch && flow == Flow::Done {
                flow = self.batch(entry)?;
            }
            match flow {
                Flow::Done => {}
                Flow::Stop => return Ok(()),
                Flow::NextFile => {
                    self.c.rec.detach(self.c.rdr.data());
                    self.c.rdr.reset(Source::Closed);
                }
            }
        }
    }

    /// Runs the rules for the records that are already in the buffer.
    fn batch(&mut self, entry: usize) -> Res<Flow> {
        loop {
            let [sep] = self.rs[..] else {
                return Ok(Flow::Done);
            };
            if self.split_stale || self.streams.epipe {
                return Ok(Flow::Done);
            }
            let Some(r) = self.c.rdr.buffered(sep) else {
                return Ok(Flow::Done);
            };
            self.c.rec.set_borrowed(r, &self.split);
            if self.nf_text.is_some() {
                self.nf_text = None;
            }
            self.count_record();
            let flow = self.exec(entry)?;
            if flow != Flow::Done {
                return Ok(flow);
            }
        }
    }

    /// Reads all input for a program with only `END`.
    fn drain(&mut self) -> Res<()> {
        loop {
            // Only the last record can matter.
            if !self.prog.end_uses_record
                && let [sep] = self.rs[..]
            {
                self.skip_all(sep);
            }
            if !self.next_record()? {
                return Ok(());
            }
        }
    }

    fn run_all(&mut self) -> Res<u8> {
        let prog = self.prog;
        let mut stop = false;
        if let Some(s) = &prog.begin {
            stop = self.exec(s.entry)? == Flow::Stop;
        }
        if !stop && !self.streams.epipe && (prog.main.is_some() || prog.end.is_some()) {
            self.phase = Phase::Main;
            self.main_rules()?;
        }
        if !self.streams.epipe
            && let Some(s) = &prog.end
        {
            self.phase = Phase::End;
            self.exec(s.entry)?;
        }
        self.streams.flush_all()?;
        Ok(
            if self.streams.epipe || (self.streams.failed && self.exit == 0) {
                2
            } else {
                self.exit
            },
        )
    }

    /// Runs the program, then closes every stream and waits for child processes.
    pub fn run(&mut self) -> Res<u8> {
        let r = self.run_all();
        if r.is_err() {
            // The first error is the one to report.
            let _ = self.streams.flush_all();
        }
        self.close();
        r
    }

    pub fn close(&mut self) {
        self.c.rdr.reset(Source::Closed);
        self.streams.close_all();
    }
}

/// Appends the replacement for `matched`. Backslash rules differ in POSIX mode only for
/// runs of backslashes that do not precede `&`.
fn push_replacement(out: &mut Vec<u8>, repl: &[u8], matched: &[u8], posix: bool) {
    let mut r = repl;
    while let Some(at) = memchr::memchr2(b'&', b'\\', r) {
        out.extend_from_slice(&r[..at]);
        r = &r[at..];
        let (text, used): (&[u8], usize) = match r {
            [b'&', ..] => (matched, 1),
            [_, b'&', ..] => (b"&", 2),
            [_, b'\\', ..] if posix => (b"\\", 2),
            [_, b'\\', b'\\', b'&', ..] => (b"\\&", 4),
            [_, b'\\', b'\\', b'\\', ..] => (b"\\\\", 4),
            [_, b'\\', b'&', ..] => (b"\\", 2),
            [_, b'\\', ..] => (b"\\\\", 2),
            _ => (b"\\", 1),
        };
        out.extend_from_slice(text);
        r = &r[used..];
    }
    out.extend_from_slice(r);
}

fn is_plain_replacement(repl: &[u8]) -> bool {
    memchr::memchr2(b'&', b'\\', repl).is_none()
}

/// Makes room for `more` bytes of a substituted text, of which `done` of `all` source bytes are
/// finished. Blood reserves the length of the source and one replacement
/// (`sub_reserve_capped`) and then doubles. For a long source, the growth so far tells how long
/// the result will be, so that hardly ever a second large buffer is needed.
#[inline(always)]
fn room(out: &mut Vec<u8>, more: usize, done: usize, all: usize, max: usize) {
    if out.capacity() - out.len() < more {
        grow(out, more, done, all, max);
    }
}

#[cold]
fn grow(out: &mut Vec<u8>, more: usize, done: usize, all: usize, max: usize) {
    /// The part of a long source that is looked at first.
    const SAMPLE: usize = 64 * 1024;
    let need = out.len() + more;
    let size = if out.is_empty() {
        // Nothing to keep, so the old buffer goes before there is a new one.
        let cap = out.capacity().min(SAMPLE);
        *out = vec![];
        if all > 16 * SAMPLE && done < SAMPLE {
            SAMPLE
        } else {
            (all + more).max(cap * 2)
        }
    } else {
        let rate = (out.len() + more) as f64 / done.max(1) as f64;
        let guess = (rate * all as f64 * 1.02) as usize + SAMPLE;
        guess
            .max(all + more)
            .max(out.capacity() + out.capacity() / 2)
    };
    out.reserve_exact(size.min(max).max(need) - out.len());
}

/// Substitutes the first or every match into `out` and returns how many there were. `out`
/// is meaningful only if there were any.
fn subst(
    re: &Regex,
    global: bool,
    posix: bool,
    repl: &[u8],
    src: &[u8],
    out: &mut Vec<u8>,
    max: usize,
) -> Res<usize> {
    let check = |n: usize| {
        if n > max {
            Err(Fail::new(TOO_LONG))
        } else {
            Ok(())
        }
    };
    let (mut count, mut copied, mut at) = (0, 0, 0);
    let plain = is_plain_replacement(repl);
    // End of the previous non-empty match: an empty match there does not count.
    let mut prev = None;
    while at <= src.len() {
        let Some(m) = re.find_at(src, at) else { break };
        if m.is_empty() && prev == Some(m.start) {
            if m.start >= src.len() {
                break;
            }
            at = m.start + re.char_step(src, m.start);
            continue;
        }
        room(out, m.start - copied + repl.len(), m.start, src.len(), max);
        out.extend_from_slice(&src[copied..m.start]);
        if plain {
            out.extend_from_slice(repl);
        } else {
            push_replacement(out, repl, &src[m.clone()], posix);
        }
        check(out.len())?;
        count += 1;
        copied = m.end;
        if !global {
            break;
        }
        if m.is_empty() {
            if m.start >= src.len() {
                break;
            }
            at = m.start + re.char_step(src, m.start);
        } else {
            prev = Some(m.end);
            at = m.end;
        }
    }
    if count > 0 {
        room(out, src.len() - copied, src.len(), src.len(), max);
        out.extend_from_slice(&src[copied..]);
        check(out.len())?;
    }
    Ok(count)
}
