//! Main rules that need no interpreter: they run over a whole buffer of records.
//!
//! The compiled code of the main rules is compared with a few common forms. Each has a
//! loop that finds lines and fields with block masks and touches only what the form needs.
//! Anything unusual (another `RS` or `FS`, long buffers, odd values) falls back to the
//! general path one record at a time, so both must agree exactly.

use heme_regex::ByteSet;
use memchr::memmem::{self, Finder};

use super::{Ctx, Res, Value, View, Vm, put_num, rel};
use crate::array::{Array, Key};
use crate::ast::{ArithOp, Func, Incr, Redir, RelOp, Special};
use crate::code::{Const, NONE, Op, Opd, Place, Program, Tag};
use crate::num;
use crate::prefilter::{Plan, Prefilter};
use crate::record::Split;
use crate::regex::Regex;
use crate::scan::{self, Line};

/// Buffers longer than this are left to the general path.
const MAX_CHUNK: usize = 1 << 20;
const MAX_FIELD: usize = 32;
/// How much longer than its input a substituted text may get before the buffer grows.
const SLACK: usize = 64 * 1024;
/// The largest count a number holds exactly.
const EXACT: f64 = 9_007_199_254_740_992.0;

pub(super) enum Shape {
    None,
    /// `{ gsub(/literal/, "text"); print }`
    GsubLiteral(u32, Vec<u8>),
    /// `{ gsub(/[set]/, "text"); print }`
    GsubSet(u32, Vec<u8>),
    /// The same with `sub`.
    Sub(u32, Vec<u8>),
    Print,
    /// `{ print toupper($0) }` when true, or `tolower`.
    Case(bool),
    /// `{ n += length($0) }`
    SumLength(Opd),
    /// `{ n++ }`
    Count(Opd),
    /// `NF > 0 { n++ }`
    CountNonEmpty(Opd),
    Fields(Fields),
}

/// A form that reads a few fields with constant numbers.
pub(super) struct Fields {
    /// `$k op x` must hold.
    cond: Option<(RelOp, usize, f64)>,
    what: What,
}

enum What {
    /// `n += $k`
    Sum(Opd, usize),
    /// `n++`
    Count(Opd),
    /// `a[$key] += $k`
    GroupField(usize, usize, usize),
    /// `a[$key] += x`
    GroupConst(usize, usize, f64),
    /// `print $a, $b` or `print $a, $b, $c`
    Print(Vec<usize>),
}

struct Code<'p> {
    prog: &'p Program,
    lits: &'p [std::rc::Rc<Regex>],
    utf8: bool,
}

impl Code<'_> {
    fn num(&self, o: Opd) -> Option<f64> {
        match (o.tag(), &self.prog.consts[..]) {
            (Tag::Const, c) => match c[o.index()] {
                Const::Num(x) => Some(x),
                _ => None,
            },
            _ => None,
        }
    }

    fn field(o: Opd) -> Option<usize> {
        (o.tag() == Tag::Field && (1..=MAX_FIELD).contains(&o.index())).then(|| o.index())
    }

    fn is_record(o: Opd) -> bool {
        o == Opd::new(Tag::Field, 0)
    }

    fn args(&self, at: u32, n: u32) -> &[Opd] {
        &self.prog.args[at as usize..(at + n) as usize]
    }

    /// The global that an instruction adds one to.
    fn counter(&self, op: &Op) -> Option<Opd> {
        match *op {
            Op::Incr {
                how: Incr::PreInc | Incr::PostInc,
                to,
                d: NONE,
            } if to.tag() == Tag::Global => Some(to),
            Op::Aug {
                op: ArithOp::Add,
                to,
                b,
                d: NONE,
            } if to.tag() == Tag::Global && self.num(b) == Some(1.0) => Some(to),
            _ => None,
        }
    }

    fn is_print_record(&self, op: &Op) -> bool {
        match *op {
            Op::Print {
                redir: Redir::None,
                at,
                n,
                ..
            } => n == 0 || (n == 1 && Self::is_record(self.args(at, n)[0])),
            _ => false,
        }
    }

    fn whole(&self, code: &[Op]) -> Shape {
        if let [op] = code {
            if self.is_print_record(op) {
                return Shape::Print;
            }
            if let Some(to) = self.counter(op) {
                return Shape::Count(to);
            }
        }
        let [a, b] = code else {
            if let [
                Op::Special { sv: Special::Nf, d },
                Op::JCmp {
                    op,
                    want: false,
                    a,
                    b,
                    ..
                },
                last,
            ] = code
                && let Some(to) = self.counter(last)
            {
                let nf = Opd::new(Tag::V, *d);
                if (*op, *a, self.num(*b)) == (RelOp::Gt, nf, Some(0.0))
                    || (*op, self.num(*a), *b) == (RelOp::Lt, Some(0.0), nf)
                {
                    return Shape::CountNonEmpty(to);
                }
            }
            return Shape::None;
        };
        match (*a, *b) {
            (
                Op::Text {
                    f: f @ (Func::Tolower | Func::Toupper),
                    d,
                    at,
                    n: 1,
                },
                Op::Print {
                    redir: Redir::None,
                    at: out,
                    n: 1,
                    ..
                },
            ) if Self::is_record(self.args(at, 1)[0])
                && self.args(out, 1)[0] == Opd::new(Tag::V, d) =>
            {
                Shape::Case(f == Func::Toupper)
            }
            (
                Op::Num {
                    f: Func::Length,
                    d,
                    at,
                    n: 1,
                },
                Op::Aug {
                    op: ArithOp::Add,
                    to,
                    b,
                    d: NONE,
                },
            ) if Self::is_record(self.args(at, 1)[0])
                && to.tag() == Tag::Global
                && b == Opd::new(Tag::F, d) =>
            {
                Shape::SumLength(to)
            }
            (Op::Sub { meta, .. }, print) if self.is_print_record(&print) => {
                self.substitution(meta)
            }
            _ => Shape::None,
        }
    }

    fn substitution(&self, meta: u32) -> Shape {
        let m = &self.prog.subs[meta as usize];
        let (Tag::Regex, Tag::Const, Place::Field(k)) = (m.pat.tag(), m.repl.tag(), m.target)
        else {
            return Shape::None;
        };
        let Const::Str(repl) = &self.prog.consts[m.repl.index()] else {
            return Shape::None;
        };
        if !Self::is_record(k) || memchr::memchr2(b'&', b'\\', repl).is_some() {
            return Shape::None;
        }
        let id = m.pat.index() as u32;
        let re = &self.lits[id as usize];
        let is_literal = re
            .as_literal()
            .is_some_and(|f| !f.needle().is_empty() && !f.needle().contains(&b'\n'));
        let is_set = re.as_set().is_some_and(|s| !s.0.contains(b'\n'));
        if !is_literal && !is_set {
            return Shape::None;
        }
        let repl = repl.clone();
        match (m.global, is_set) {
            (true, true) if repl.len() <= 16 => Shape::GsubSet(id, repl),
            (true, false) if repl.len() <= 4096 => Shape::GsubLiteral(id, repl),
            (false, _) if repl.len() <= 4096 => Shape::Sub(id, repl),
            _ => Shape::None,
        }
    }

    fn fields(&self, mut code: &[Op], end: u32) -> Option<Fields> {
        let mut cond = None;
        if let [
            Op::JCmp {
                op,
                want: false,
                a,
                b,
                t,
            },
            rest @ ..,
        ] = code
            && *t == end
        {
            cond = Some(match (Self::field(*a), self.num(*b)) {
                (Some(k), Some(x)) => (*op, k, x),
                _ => (op.flip(), Self::field(*b)?, self.num(*a)?),
            });
            code = rest;
        }
        let [op] = code else { return None };
        let what = match *op {
            _ if cond.is_some() && self.counter(op).is_some() => What::Count(self.counter(op)?),
            Op::Aug {
                op: ArithOp::Add,
                to,
                b,
                d: NONE,
            } if to.tag() == Tag::Global => What::Sum(to, Self::field(b)?),
            Op::AugElem {
                op: ArithOp::Add,
                arr,
                k,
                b,
            } => {
                let (arr, key) = (arr.split().ok()?, Self::field(k)?);
                match (Self::field(b), self.num(b)) {
                    (Some(b), _) => What::GroupField(arr, key, b),
                    (_, Some(x)) => What::GroupConst(arr, key, x),
                    _ => return None,
                }
            }
            Op::IncrElem {
                how: Incr::PreInc | Incr::PostInc,
                arr,
                k,
                d: NONE,
            } => What::GroupConst(arr.split().ok()?, Self::field(k)?, 1.0),
            Op::Print {
                redir: Redir::None,
                at,
                n: n @ 2..=3,
                ..
            } => {
                let ks = self.args(at, n).iter().map(|o| Self::field(*o));
                What::Print(ks.collect::<Option<_>>()?)
            }
            _ => return None,
        };
        Some(Fields { cond, what })
    }

    fn shape(&self, code: &[Op], end: u32) -> Shape {
        match self.whole(code) {
            Shape::None => self.fields(code, end).map_or(Shape::None, Shape::Fields),
            // Case mapping and lengths work on bytes only.
            Shape::Case(_) | Shape::SumLength(_) if self.utf8 => Shape::None,
            s => s,
        }
    }
}

impl Fields {
    /// Calls `run` for each line from `lo` that passes. Returns the number of lines.
    #[inline(always)]
    fn each(
        &self,
        text: &[u8],
        lo: usize,
        convfmt: &[u8],
        utf8: bool,
        mut run: impl FnMut(&Line),
    ) -> usize {
        let (mut at, mut lines) = (lo, 0);
        while at < text.len() {
            let line = Line::new(text, at);
            at = line.end + 1;
            lines += 1;
            if self.passes(text, &line, convfmt, utf8) {
                run(&line);
            }
        }
        lines
    }

    /// Returns the number of lines, and of those that pass. The condition is added up, not
    /// branched on, because nothing about it is predictable.
    fn count(&self, text: &[u8], lo: usize, convfmt: &[u8], utf8: bool) -> (usize, usize) {
        let (mut at, mut lines, mut n) = (lo, 0, 0);
        while at < text.len() {
            let line = Line::new(text, at);
            at = line.end + 1;
            lines += 1;
            n += usize::from(self.passes(text, &line, convfmt, utf8));
        }
        (lines, n)
    }

    #[inline(always)]
    fn passes(&self, text: &[u8], line: &Line, convfmt: &[u8], utf8: bool) -> bool {
        let Some((op, k, x)) = self.cond else {
            return true;
        };
        let (lo, hi) = line.word(text, k);
        let s = &text[lo..hi];
        match num::parse_short(s) {
            Some(v) => rel(op, &v, &x),
            None => compare_slow(op, s, x, convfmt, utf8),
        }
    }
}

#[inline(never)]
fn compare_slow(op: RelOp, s: &[u8], x: f64, convfmt: &[u8], utf8: bool) -> bool {
    if s.is_empty() {
        return rel(op, &0.0, &x);
    }
    match View::Input(s).is_numeric_looking() {
        Some(v) => rel(op, &v, &x),
        None => {
            let mut text = vec![];
            num::push_num(&mut text, x, convfmt, utf8);
            rel(op, s, &text[..])
        }
    }
}

/// The value of a number variable, or `None` if it holds text.
fn plain(v: &Value) -> Option<f64> {
    match v {
        Value::Num(x) => Some(*x),
        Value::Uninit => Some(0.0),
        _ => None,
    }
}

/// Adds `n` to a counter if the result is what counting one by one would give.
pub(super) fn add_count(v: &mut Value, n: usize) -> bool {
    match plain(v) {
        Some(x)
            if (0.0..=EXACT).contains(&x) && x.trunc() == x && n <= EXACT as usize - x as usize =>
        {
            if n > 0 {
                put_num(v, x + n as f64);
            }
            true
        }
        _ => false,
    }
}

/// Appends `text[lo..hi]`. Short pieces are copied as one block of fixed size, without a
/// call.
#[inline(always)]
fn push_piece(out: &mut Vec<u8>, text: &[u8], (lo, hi): (usize, usize)) {
    const WIDE: usize = 32;
    let n = hi - lo;
    if n > WIDE || text.len() - lo < WIDE || out.capacity() - out.len() < WIDE {
        out.extend_from_slice(&text[lo..hi]);
        return;
    }
    // SAFETY: `text` has 32 bytes from `lo` and `out` has room for 32 after its length.
    // They are separate allocations. The length then covers `n <= 32` of the new bytes.
    unsafe {
        let to = out.as_mut_ptr().add(out.len());
        std::ptr::copy_nonoverlapping(text.as_ptr().add(lo), to, WIDE);
        out.set_len(out.len() + n);
    }
}

/// Adds to array elements chosen by a short key, remembering where recent keys are.
struct Groups<'a> {
    arr: &'a mut Array,
    recent: [u32; 64],
    on: bool,
}

impl Groups<'_> {
    const MAX: usize = 256;

    #[inline(always)]
    fn slot(key: &[u8]) -> usize {
        let n = key.len();
        let word = |s: &[u8]| u64::from_le_bytes(s.try_into().expect("eight bytes"));
        let half = |s: &[u8]| u64::from(u32::from_le_bytes(s.try_into().expect("four bytes")));
        let x = if n >= 8 {
            word(&key[..8]) ^ word(&key[n - 8..])
        } else if n >= 4 {
            half(&key[..4]) ^ half(&key[n - 4..]) << 32
        } else if n > 0 {
            u64::from(key[0]) | u64::from(key[n / 2]) << 8 | u64::from(key[n - 1]) << 16
        } else {
            0
        };
        ((x ^ n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 58) as usize
    }

    #[inline(always)]
    fn add(&mut self, key: &[u8], x: f64) {
        let slot = if self.on { Self::slot(key) } else { 0 };
        if self.on
            && let Some(v) = self.arr.at(self.recent[slot] as usize, key)
        {
            let new = v.num() + x;
            return put_num(v, new);
        }
        let i = self.arr.position(Key::Text(key));
        self.on = self.arr.is_solid() && self.arr.len() <= Self::MAX;
        self.recent[slot] = i as u32;
        let v = self.arr.value_at(i);
        let new = v.num() + x;
        put_num(v, new);
    }
}

/// A replacement, padded so that a short one can be copied as a block.
struct Piece(Vec<u8>, usize);

impl Piece {
    fn new(s: &[u8]) -> Piece {
        let mut v = s.to_vec();
        v.resize(s.len().max(32), 0);
        Piece(v, s.len())
    }

    #[inline(always)]
    fn push(&self, out: &mut Vec<u8>) {
        push_piece(out, &self.0, (0, self.1));
    }
}

pub(super) fn gsub_literal(f: &Finder, repl: &[u8], text: &[u8], out: &mut Vec<u8>) {
    let needle = f.needle();
    if let ([a], [b]) = (needle, repl) {
        out.extend(text.iter().map(|c| if c == a { *b } else { *c }));
        return;
    }
    if needle.len() == repl.len() {
        let base = out.len();
        out.extend_from_slice(text);
        for at in scan::Pairs::new(text, needle) {
            scan::overwrite(&mut out[base + at..][..repl.len()], repl);
        }
        return;
    }
    let mut from = 0;
    let repl = Piece::new(repl);
    // Room for some growth; a buffer that doubled for a few longer pieces would stay big.
    out.reserve(text.len() + SLACK);
    for at in scan::Pairs::new(text, needle) {
        push_piece(out, text, (from, at));
        repl.push(out);
        from = at + needle.len();
    }
    out.extend_from_slice(&text[from..]);
}

pub(super) fn gsub_set(set: &ByteSet, plus: bool, repl: &[u8], text: &[u8], out: &mut Vec<u8>) {
    let mut from = 0;
    let repl = Piece::new(repl);
    // Room for some growth; a buffer that doubled for a few longer pieces would stay big.
    out.reserve(text.len() + SLACK);
    while let Some(at) = set.find_first(text, from) {
        push_piece(out, text, (from, at));
        repl.push(out);
        from = at + 1;
        while plus && from < text.len() && set.contains(text[from]) {
            from += 1;
        }
    }
    out.extend_from_slice(&text[from..]);
}

/// Replaces the first match in each line.
fn sub_each(re: &Regex, repl: &[u8], text: &[u8], out: &mut Vec<u8>) {
    let mut from = 0;
    while let Some(m) = re.find_at(text, from) {
        out.extend_from_slice(&text[from..m.start]);
        out.extend_from_slice(repl);
        let end = m.end + memchr::memchr(b'\n', &text[m.end..]).map_or(0, |n| n + 1);
        out.extend_from_slice(&text[m.end..end]);
        from = end;
    }
    out.extend_from_slice(&text[from..]);
}

/// The prefilter of the main rules and what can be done with it.
pub(super) struct Filter {
    needs: Prefilter,
    pub plan: Plan,
    /// The separator the plan was last checked against.
    sep: Option<(u8, bool)>,
    /// What an exactly matching record leads to.
    exact: Exact,
    /// Consecutive records that all had a hit. Searching stops paying off then.
    streak: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Exact {
    /// Nothing special: the rule runs.
    Rule,
    Print,
    Count(Opd),
}

/// What is known about the next record after searching the buffer.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hit {
    /// It was not searched.
    Unknown,
    /// It contains the first needle but may lack others.
    Maybe,
    /// It passes the prefilter.
    Yes,
}

/// Whether the main rules have to see a record.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Passed {
    /// The prefilter does not apply.
    Unknown,
    /// It was not used because every recent record passed.
    Skipped,
    No,
    Yes,
}

impl Filter {
    const LONG_STREAK: u8 = 32;

    fn applies(&mut self, sep: u8) -> bool {
        match self.sep {
            Some((s, ok)) if s == sep => ok,
            _ => {
                let ok = Plan::fits(&self.needs, sep);
                self.sep = Some((sep, ok));
                ok
            }
        }
    }
}

impl Vm<'_> {
    /// Looks for a form that needs no interpreter.
    pub(super) fn shape(&self) -> Shape {
        let code = Code {
            prog: self.prog,
            lits: self.lits,
            utf8: self.opt.utf8,
        };
        match &self.prog.main {
            Some(s) if !self.prog.end_uses_record => {
                code.shape(&self.prog.code[s.entry..s.end], s.end as u32)
            }
            _ => Shape::None,
        }
    }

    pub(super) fn filter(&self) -> Option<Filter> {
        let prog = self.prog;
        let main = prog.main.as_ref().filter(|_| !prog.end_uses_record)?;
        let plan = Plan::new(&prog.prefilter)?;
        let code = Code {
            prog,
            lits: self.lits,
            utf8: self.opt.utf8,
        };
        let exact = match prog.exact_body {
            Some(at) if plan.hit_is_enough() => match &prog.code[at..main.end] {
                [op] if code.is_print_record(op) => Exact::Print,
                [op] => code.counter(op).map_or(Exact::Rule, Exact::Count),
                _ => Exact::Rule,
            },
            _ => Exact::Rule,
        };
        Some(Filter {
            needs: prog.prefilter.clone(),
            plan,
            sep: None,
            exact,
            streak: 0,
        })
    }

    fn count_seps(&self, sep: u8, lo: usize, hi: usize) -> usize {
        if !self.prog.uses_nr {
            return 0;
        }
        memchr::memchr_iter(sep, &self.c.rdr.data()[lo..hi]).count()
    }

    /// Consumes input up to `to`, which contains `n` records.
    fn consume(&mut self, to: usize, n: usize) {
        self.c.rdr.pos = to;
        self.skipped(n);
    }

    /// Consumes every complete record in the buffer unseen.
    pub(super) fn skip_all(&mut self, sep: u8) {
        if let Some((lo, hi)) = self.c.rdr.complete(sep, usize::MAX) {
            let n = self.count_seps(sep, lo, hi);
            self.consume(hi, n);
        }
    }

    /// How much input `shape` takes at once.
    pub(super) fn max_chunk(&self, shape: &Shape) -> usize {
        match shape {
            Shape::GsubLiteral(re, repl) => {
                let n = self.lits[*re as usize].as_literal();
                let n = n.map_or(1, |f| f.needle().len());
                // The longest possible result must stay within the limit for strings.
                (super::MAX_STR / repl.len().max(1) * n).min(MAX_CHUNK)
            }
            Shape::GsubSet(..) => 128 * 1024,
            _ => MAX_CHUNK,
        }
    }

    /// Runs the whole buffer through `shape`. Returns whether it did.
    pub(super) fn run_shape(&mut self, shape: &Shape) -> Res<bool> {
        if self.split_stale || !self.c.rdr.is_open() {
            return Ok(false);
        }
        let sep = match (&self.rs[..], shape) {
            ([sep], _) => *sep,
            ([a, b], Shape::Count(to)) => return Ok(self.count_pairs([*a, *b], *to)),
            _ => return Ok(false),
        };
        let same_ors = self.ors == [sep];
        let ok = match shape {
            Shape::None => false,
            Shape::GsubLiteral(..) | Shape::GsubSet(..) | Shape::Sub(..) => {
                sep == b'\n' && same_ors
            }
            Shape::Print => same_ors,
            Shape::Case(_) => same_ors && !sep.is_ascii_alphabetic(),
            Shape::SumLength(_) | Shape::Count(_) => true,
            Shape::CountNonEmpty(_) => {
                sep == b'\n' && matches!(self.split, Split::Blanks | Split::Byte(_))
            }
            Shape::Fields(_) => sep == b'\n' && matches!(self.split, Split::Blanks),
        };
        if !ok {
            return Ok(false);
        }
        let Some((lo, hi)) = self.c.rdr.complete(sep, self.max_chunk(shape)) else {
            return Ok(false);
        };
        if let Shape::Fields(f) = shape {
            return self.run_fields(f, lo, hi);
        }
        let text = &self.c.rdr.data()[lo..hi];
        let lines = || memchr::memchr_iter(sep, text).count();
        let out = &mut self.streams.out;
        match shape {
            Shape::Print => out.extend_from_slice(text),
            Shape::Case(upper) => {
                let base = out.len();
                out.extend_from_slice(text);
                if *upper {
                    out[base..].make_ascii_uppercase();
                } else {
                    out[base..].make_ascii_lowercase();
                }
            }
            Shape::GsubLiteral(re, repl) => {
                let re = self.lits[*re as usize].as_literal();
                gsub_literal(re.expect("checked before"), repl, text, out);
            }
            Shape::GsubSet(re, repl) => {
                let (set, plus) = self.lits[*re as usize].as_set().expect("checked before");
                gsub_set(set, plus, repl, text, out);
            }
            Shape::Sub(re, repl) => sub_each(&self.lits[*re as usize], repl, text, out),
            Shape::Count(to) | Shape::SumLength(to) | Shape::CountNonEmpty(to) => {
                let n = match shape {
                    Shape::Count(_) => lines(),
                    Shape::SumLength(_) => text.len() - lines(),
                    _ => scan::count_nonempty(text, matches!(self.split, Split::Blanks)),
                };
                let v = &mut self.c.globals[to.index()];
                // A sum exists even when every record is empty.
                if !matches!(shape, Shape::CountNonEmpty(_)) && matches!(v, Value::Uninit) {
                    *v = Value::Num(0.0);
                }
                if !add_count(v, n) {
                    return Ok(false);
                }
            }
            Shape::None | Shape::Fields(_) => unreachable!("handled above"),
        }
        let n = self.count_seps(sep, lo, hi);
        self.consume(hi, n);
        self.streams.check_out()?;
        Ok(true)
    }

    /// `{ n++ }` with a separator of two ordinary characters.
    fn count_pairs(&mut self, sep: [u8; 2], to: Opd) -> bool {
        let meta = |b: u8| b"^$.*+?()[]{}|\\".contains(&b);
        if sep
            .iter()
            .any(|b| meta(*b) || (self.opt.utf8 && !b.is_ascii()))
        {
            return false;
        }
        let pos = self.c.rdr.pos;
        let (mut n, mut end) = (0, pos);
        for at in memmem::find_iter(&self.c.rdr.data()[pos..], &sep) {
            n += 1;
            end = pos + at + 2;
        }
        if n == 0 || !add_count(&mut self.c.globals[to.index()], n) {
            return false;
        }
        self.consume(end, n);
        true
    }

    fn run_fields(&mut self, f: &Fields, lo: usize, hi: usize) -> Res<bool> {
        let Ctx {
            rdr,
            globals,
            convfmt,
            ofs,
            utf8,
            ..
        } = &mut self.c;
        let text = &rdr.data()[..hi];
        let (convfmt, utf8) = (&convfmt[..], *utf8);
        let word = |line: &Line, k: usize| {
            let (lo, hi) = line.word(text, k);
            &text[lo..hi]
        };
        let lines = match &f.what {
            What::Sum(to, k) => {
                let v = &mut globals[to.index()];
                let Some(mut sum) = plain(v) else {
                    return Ok(false);
                };
                let mut any = false;
                let lines = f.each(text, lo, convfmt, utf8, |line| {
                    sum += num::to_num(word(line, *k));
                    any = true;
                });
                if any {
                    put_num(v, sum);
                }
                lines
            }
            What::Count(to) => {
                let v = &mut globals[to.index()];
                let Some(mut sum) = plain(v) else {
                    return Ok(false);
                };
                let (lines, n) = f.count(text, lo, convfmt, utf8);
                if !add_count(v, n) {
                    (0..n).for_each(|_| sum += 1.0);
                    put_num(v, sum);
                }
                lines
            }
            What::GroupField(id, key, k) => {
                let mut g = Groups {
                    arr: &mut self.arrs[*id],
                    recent: [u32::MAX; 64],
                    on: false,
                };
                f.each(text, lo, convfmt, utf8, |line| {
                    g.add(word(line, *key), num::to_num(word(line, *k)));
                })
            }
            What::GroupConst(id, key, x) => {
                let mut g = Groups {
                    arr: &mut self.arrs[*id],
                    recent: [u32::MAX; 64],
                    on: false,
                };
                f.each(text, lo, convfmt, utf8, |line| {
                    g.add(word(line, *key), *x);
                })
            }
            What::Print(ks) => {
                let ([ofs], [ors]) = (&ofs[..], &self.ors[..]) else {
                    return Ok(false);
                };
                let out = &mut self.streams.out;
                let last = ks.len() - 1;
                f.each(text, lo, convfmt, utf8, |line| {
                    out.reserve(128);
                    for (i, k) in ks.iter().enumerate() {
                        let end = if i == last { *ors } else { *ofs };
                        push_piece(out, text, line.word(text, *k));
                        out.push(end);
                    }
                })
            }
        };
        self.consume(hi, lines);
        self.streams.check_out()?;
        Ok(true)
    }

    /// Uses the prefilter on the buffer. Returns what is known about the next record.
    pub(super) fn apply_filter(&mut self, f: &mut Filter) -> Res<Hit> {
        let [sep] = self.rs[..] else {
            return Ok(Hit::Unknown);
        };
        if !f.applies(sep) || !self.c.rdr.is_open() {
            return Ok(Hit::Unknown);
        }
        match f.exact {
            Exact::Print if self.ors == [sep] => {
                self.print_hits(&f.plan, sep)?;
                return Ok(Hit::Unknown);
            }
            Exact::Count(to) if self.nf_text.is_none() && self.count_hits(&f.plan, sep, to) => {
                return Ok(Hit::Unknown);
            }
            _ => {}
        }
        if f.streak >= Filter::LONG_STREAK {
            return Ok(Hit::Unknown);
        }
        let before = self.c.rdr.pos;
        let hit = self.skip_to_hit(&f.plan, sep);
        f.streak = if hit != Hit::Unknown && self.c.rdr.pos == before {
            f.streak + 1
        } else {
            0
        };
        Ok(hit)
    }

    /// Decides what to do with the current record after `apply_filter` said `hit`.
    pub(super) fn check(&self, f: &mut Filter, hit: Hit) -> Passed {
        let [sep] = self.rs[..] else {
            return Passed::Unknown;
        };
        if hit == Hit::Yes {
            return Passed::Yes;
        }
        if !f.applies(sep) {
            return Passed::Unknown;
        }
        if f.streak >= Filter::LONG_STREAK {
            f.streak = 0;
            return Passed::Skipped;
        }
        let text = self.c.rec.raw(self.c.rdr.data());
        let passes = if hit == Hit::Maybe {
            f.plan.matches_rest(text)
        } else {
            f.plan.matches(text)
        };
        if passes { Passed::Yes } else { Passed::No }
    }

    fn skip_to_hit(&mut self, plan: &Plan, sep: u8) -> Hit {
        let (pos, end) = (self.c.rdr.pos, self.c.rdr.end);
        if pos >= end {
            return Hit::Unknown;
        }
        let text = &self.c.rdr.data()[pos..];
        let hit = plan.first_hit(text);
        let limit = hit.unwrap_or(text.len());
        if let Some(last) = memchr::memrchr(sep, &text[..limit]) {
            let n = self.count_seps(sep, pos, pos + last + 1);
            self.consume(pos + last + 1, n);
        }
        match hit {
            None => Hit::Unknown,
            Some(_) if plan.hit_is_enough() => Hit::Yes,
            Some(_) => Hit::Maybe,
        }
    }

    /// Prints every complete record with a hit; neighbours are copied together.
    fn print_hits(&mut self, plan: &Plan, sep: u8) -> Res<()> {
        let Some((lo, hi)) = self.c.rdr.complete(sep, usize::MAX) else {
            return Ok(());
        };
        let text = &self.c.rdr.data()[lo..hi];
        let out = &mut self.streams.out;
        let (mut at, mut run) = (0, 0..0);
        while let Some(hit) = plan.first_hit(&text[at..]) {
            let hit = at + hit;
            let from = memchr::memrchr(sep, &text[at..hit]).map_or(at, |n| at + n + 1);
            let to = hit + memchr::memchr(sep, &text[hit..]).map_or(0, |n| n + 1);
            if run.end == from {
                run.end = to;
            } else {
                out.extend_from_slice(&text[run]);
                run = from..to;
            }
            at = to;
        }
        out.extend_from_slice(&text[run]);
        let n = self.count_seps(sep, lo, hi);
        self.consume(hi, n);
        self.streams.check_out()
    }

    /// Counts the complete records with a hit.
    fn count_hits(&mut self, plan: &Plan, sep: u8, to: Opd) -> bool {
        let Some((lo, hi)) = self.c.rdr.complete(sep, usize::MAX) else {
            return true;
        };
        let text = &self.c.rdr.data()[lo..hi];
        let (mut at, mut n) = (0, 0);
        while let Some(hit) = plan.first_hit(&text[at..]) {
            n += 1;
            at += hit;
            at += memchr::memchr(sep, &text[at..]).map_or(0, |n| n + 1);
        }
        if !add_count(&mut self.c.globals[to.index()], n) {
            return false;
        }
        let n = self.count_seps(sep, lo, hi);
        self.consume(hi, n);
        true
    }
}
