//! Tests and output for one object whose wanted values a walk has captured.
use super::doc::{length, skip_count};
use super::plan::{Emit, FastPlan, Field, Lit, NumLit, Pred, Rhs, Src, Template};
use super::scan::{
    Dup, Span, Track, WALK, Walk, cmp_body, digit, is_canonical, needs_layout, push_str, walk_trie,
};
use super::{Hit, Step, emitted, identity};
use crate::ast::Bin;
use crate::num;
use crate::ops::Op;
use crate::write::{Format, Style};
use std::cmp::Ordering;

fn holds(op: Bin, o: Ordering) -> bool {
    match op {
        Bin::Eq => o.is_eq(),
        Bin::Ne => o.is_ne(),
        Bin::Lt => o.is_lt(),
        Bin::Le => o.is_le(),
        Bin::Gt => o.is_gt(),
        _ => o.is_ge(),
    }
}

/// Exact order of two numbers, or nothing when it would take decimal arithmetic.
fn cmp_num(n: &[u8], rhs: &NumLit) -> Option<Ordering> {
    let neg = n[0] == b'-';
    let digits = &n[usize::from(neg)..];
    let len = digits.iter().take_while(|c| digit(**c)).count();
    if len < digits.len() {
        let point = digits[len] == b'.' && rhs.exact;
        return parse_short(n).filter(|_| point)?.partial_cmp(&rhs.f);
    }
    if len <= 18 {
        let v = digits
            .iter()
            .fold(0i64, |a, c| a * 10 + i64::from(c - b'0'));
        let v = if neg { -v } else { v };
        if let Some(r) = rhs.int {
            return Some(v.cmp(&r));
        }
        if !rhs.is_int {
            return (v as f64)
                .partial_cmp(&rhs.f)
                .filter(|_| len <= 15 && rhs.exact);
        }
    } else if !rhs.is_int {
        return None;
    }
    // Two integers, at least one of them long: compare signs, then lengths, then digits.
    let other = rhs.text.as_bytes();
    let other_neg = other[0] == b'-';
    let other = &other[usize::from(other_neg)..];
    let zero = digits == b"0";
    let o = digits
        .len()
        .cmp(&other.len())
        .then_with(|| digits.cmp(other));
    Some(match (neg && !zero, other_neg) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (true, true) => o.reverse(),
        (false, false) => o,
    })
}

/// jq's order of kinds, from a value's first byte.
fn rank(c: u8) -> u8 {
    match c {
        b'n' => 0,
        b'f' | b't' => 1,
        b'"' => 3,
        b'[' => 4,
        b'{' => 5,
        _ => 2,
    }
}

/// The captured values of one object.
pub struct Found<'a> {
    pub d: &'a [u8],
    pub slots: &'a [Span],
    pub st: Walk,
}

impl Found<'_> {
    fn get(&self, slot: usize) -> Option<Span> {
        (self.st.present >> slot & 1 == 1).then(|| self.slots[slot])
    }
    fn plain(&self, slot: usize) -> bool {
        self.st.plain >> slot & 1 == 1
    }

    fn cmp(&self, slot: usize, op: Bin, rhs: &Lit) -> Option<bool> {
        let want = match rhs {
            Lit::Null => 0,
            Lit::Bool(_) => 1,
            Lit::Num(_) => 2,
            Lit::Str(_) => 3,
        };
        let Some(at) = self.get(slot) else {
            return Some(holds(op, 0.cmp(&want)));
        };
        let c = self.d[at.start];
        let kinds = rank(c).cmp(&want);
        if kinds.is_ne() {
            return Some(holds(op, kinds));
        }
        let o = match rhs {
            Lit::Null => Ordering::Equal,
            Lit::Bool(b) => (c == b't').cmp(b),
            Lit::Num(n) => cmp_num(at.of(self.d), n)?,
            Lit::Str(s) => {
                let body = Span {
                    start: at.start + 1,
                    end: at.end - 1,
                };
                if self.plain(slot) && matches!(op, Bin::Eq | Bin::Ne) {
                    return Some((body.of(self.d) == s.as_bytes()) == (op == Bin::Eq));
                }
                cmp_body(self.d, body, !self.plain(slot), s.as_bytes())
            }
        };
        Some(holds(op, o))
    }

    pub fn test(&self, p: &Pred) -> Option<bool> {
        match p {
            Pred::Cmp(slot, op, rhs) => self.cmp(*slot, *op, rhs),
            Pred::Truthy(slot) => {
                let first = self.get(*slot).map(|at| self.d[at.start]);
                Some(!matches!(first, None | Some(b'n' | b'f')))
            }
            Pred::Not(p) => Some(!self.test(p)?),
            Pred::And(a, b) => Some(self.test(a)? && self.test(b)?),
            Pred::Or(a, b) => Some(self.test(a)? || self.test(b)?),
        }
    }

    /// Writes one captured value; containers need the evaluator.
    #[inline]
    pub fn push(&self, out: &mut Vec<u8>, slot: usize, raw: bool) -> Option<bool> {
        let Some(at) = self.get(slot) else {
            out.extend_from_slice(b"null");
            return Some(false);
        };
        let plain = self.plain(slot);
        let c = self.d[at.start];
        if c == b'"' {
            push_str(out, self.d, at, !plain, raw);
            return Some(true);
        }
        let text = at.of(self.d);
        if !plain || (is_number(c) && needs_layout(text)) {
            return None;
        }
        out.extend_from_slice(text);
        Some(c != b'n' && c != b'f')
    }

    /// Whether a wanted value is not a scalar.
    fn odd(&self, mask: u64, strings: bool) -> bool {
        let mut rest = self.st.present & mask & !self.st.plain;
        while rest != 0 {
            let slot = rest.trailing_zeros() as usize;
            if !strings || self.d[self.slots[slot].start] != b'"' {
                return true;
            }
            rest &= rest - 1;
        }
        false
    }

    fn construct(
        &self,
        out: &mut Vec<u8>,
        fields: &[Field],
        suffix: &str,
        mask: u64,
        root: usize,
    ) -> Option<()> {
        if self.odd(mask, true) {
            return None;
        }
        for f in fields {
            out.extend_from_slice(f.prefix.as_bytes());
            match &f.src {
                Src::Slot(slot) => {
                    self.push(out, *slot, false)?;
                }
                Src::Const(text) => out.extend_from_slice(text.as_bytes()),
                Src::RootLen => num::push_i64(out, root as i64),
            }
        }
        out.extend_from_slice(suffix.as_bytes());
        Some(())
    }

    fn template(
        &self,
        out: &mut Vec<u8>,
        mode: Template,
        fields: &[Field],
        suffix: &str,
        mask: u64,
    ) -> Option<()> {
        let text = mode == Template::Interp;
        if self.odd(mask, text) {
            return None;
        }
        for (i, f) in fields.iter().enumerate() {
            if text {
                out.extend_from_slice(f.prefix.as_bytes());
            } else if i > 0 {
                out.push(if mode == Template::Csv { b',' } else { b'\t' });
            }
            let Src::Slot(slot) = f.src else {
                continue;
            };
            let first = self.get(slot).map(|at| self.d[at.start]);
            match first {
                // A row leaves the cell empty.
                None | Some(b'n') if !text => {}
                Some(b'"') if mode == Template::Csv => {
                    out.extend_from_slice(self.slots[slot].of(self.d));
                }
                _ => {
                    self.push(out, slot, true)?;
                }
            }
        }
        out.extend_from_slice(suffix.as_bytes());
        Some(())
    }

    /// A pair of short numbers combined.
    pub fn pair(&self, op: Bin, a: usize, b: usize) -> Option<f64> {
        let number = |slot| {
            let at = self.get(slot)?;
            parse_short(at.of(self.d)).filter(|_| is_number(self.d[at.start]))
        };
        combine(op, number(a)?, number(b)?)
    }

    fn arith(
        &self,
        out: &mut Vec<u8>,
        slot: usize,
        op: Bin,
        rhs: &Rhs,
        flipped: bool,
    ) -> Option<()> {
        let at = self.get(slot).filter(|at| self.d[at.start] != b'n');
        let Some(at) = at else {
            if op != Bin::Add {
                return None;
            }
            out.extend_from_slice(rhs.alone.as_bytes());
            return Some(());
        };
        let text = at.of(self.d);
        if !is_number(text[0]) {
            return None;
        }
        if let (Some(a), Some(b)) = (num::canon_int(text), rhs.int) {
            let (a, b) = if flipped { (b, a) } else { (a, b) };
            if let Some(v) = safe_arith(op, a, b) {
                num::push_i64(out, v);
                return Some(());
            }
        }
        let a = parse_short(text)?;
        let (a, b) = if flipped { (rhs.f, a) } else { (a, rhs.f) };
        num::push_double(out, combine(op, a, b)?);
        Some(())
    }

    /// Writes the plan's output for the object `at..end`, with its line end.
    #[inline]
    pub fn emit(
        &self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        at: Span,
        emit: &Emit,
        f: &Format,
        root: usize,
    ) -> Hit {
        let end = at.end;
        let join = f.style == Style::Join;
        let raw = f.style != Style::Json;
        let mut truthy = true;
        match emit {
            Emit::Field(slot) => truthy = self.push(out, *slot, raw)?,
            Emit::Whole => {
                if !f.compact || f.sorted || !self.st.clean || !self.st.unique {
                    return None;
                }
                out.extend_from_slice(at.of(self.d));
            }
            Emit::Construct {
                fields,
                suffix,
                mask,
            } => {
                self.construct(out, fields, suffix, *mask, root)?;
                return emitted(end);
            }
            Emit::Template {
                mode,
                fields,
                suffix,
                mask,
            } => {
                self.template(out, *mode, fields, suffix, *mask)?;
                return emitted(end);
            }
            Emit::Pair(op, a, b) => num::push_double(out, self.pair(*op, *a, *b)?),
            Emit::Arith {
                slot,
                op,
                rhs,
                flipped,
            } => self.arith(out, *slot, *op, rhs, *flipped)?,
            Emit::Op(slot, op) => self.apply(out, dup, *slot, *op, raw)?,
        }
        if !join {
            out.push(b'\n');
        }
        Some(Step::Emitted { end, truthy })
    }

    fn apply(
        &self,
        out: &mut Vec<u8>,
        dup: &mut Dup,
        slot: usize,
        op: Op,
        raw: bool,
    ) -> Option<()> {
        let at = self.get(slot);
        let first = at.map_or(b'n', |at| self.d[at.start]);
        let at = at.unwrap_or_default();
        match op {
            Op::Type => {
                let kind = match first {
                    b'"' => "string",
                    b'n' => "null",
                    b't' | b'f' => "boolean",
                    b'[' => "array",
                    b'{' => "object",
                    _ => "number",
                };
                if raw {
                    out.extend_from_slice(kind.as_bytes());
                } else {
                    out.extend_from_slice(format!("\"{kind}\"").as_bytes());
                }
            }
            Op::AsciiDowncase | Op::AsciiUpcase => {
                if first != b'"' || !self.plain(slot) {
                    return None;
                }
                let start = out.len();
                out.extend_from_slice(if raw { at.body(self.d) } else { at.of(self.d) });
                if op == Op::AsciiDowncase {
                    out[start..].make_ascii_lowercase();
                } else {
                    out[start..].make_ascii_uppercase();
                }
            }
            Op::Tojson if raw => {
                self.push(out, slot, false)?;
            }
            Op::Tojson => {
                if first == b'"' && !self.plain(slot) && !is_canonical(at.body(self.d)) {
                    return None;
                }
                let start = out.len();
                self.push(out, slot, false)?;
                let text = out.split_off(start);
                out.push(b'"');
                for c in text {
                    if matches!(c, b'"' | b'\\') {
                        out.push(b'\\');
                    }
                    out.push(c);
                }
                out.push(b'"');
            }
            _ => {
                let n = match first {
                    b'n' => 0,
                    b'[' => skip_count(self.d, at.start)?.0,
                    _ => length(dup, self.d, at.start, false)?.0,
                };
                num::push_i64(out, n as i64);
            }
        }
        Some(())
    }
}

pub fn is_number(c: u8) -> bool {
    c == b'-' || digit(c)
}

const SAFE: i64 = 999_999_999_999_999;

/// Integer arithmetic whose result a double holds exactly.
pub fn safe_arith(op: Bin, a: i64, b: i64) -> Option<i64> {
    let safe = |v: &i64| (-SAFE..=SAFE).contains(v);
    if !safe(&a) || !safe(&b) {
        return None;
    }
    let v = match op {
        Bin::Add => a + b,
        Bin::Sub => a - b,
        // Zero times a negative number is -0.
        Bin::Mul if (a == 0 && b < 0) || (b == 0 && a < 0) => return None,
        Bin::Mul => a.checked_mul(b)?,
        _ => return None,
    };
    Some(v).filter(safe)
}

/// Double arithmetic, when the result is finite.
pub fn combine(op: Bin, a: f64, b: f64) -> Option<f64> {
    let v = match op {
        Bin::Add => a + b,
        Bin::Sub => a - b,
        Bin::Mul => a * b,
        _ => return None,
    };
    v.is_finite().then_some(v)
}

const POW10: [f64; 16] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

/// Clinger's exact path: at most 15 digits, and at most 15 of them after the point.
#[inline]
pub fn parse_short(n: &[u8]) -> Option<f64> {
    let neg = *n.first()? == b'-';
    let (mut v, mut sig, mut frac, mut point) = (0u64, 0, 0usize, false);
    for c in &n[usize::from(neg)..] {
        match c {
            b'0'..=b'9' => {
                if sig > 0 || *c != b'0' {
                    sig += 1;
                    v = v * 10 + u64::from(c - b'0');
                }
                frac += usize::from(point);
                if sig > 15 || frac > 15 {
                    return None;
                }
            }
            b'.' if !point => point = true,
            _ => return None,
        }
    }
    let f = v as f64 / POW10[frac];
    Some(if neg { -f } else { f })
}

impl FastPlan {
    /// Walks the object at `at` and tests it. The answer is its end and whether it passes.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn matches(
        &self,
        d: &[u8],
        at: usize,
        depth: usize,
        track: Track,
        slots: &mut [Span],
        st: &mut Walk,
        dup: &mut Dup,
    ) -> Option<(usize, bool)> {
        if track != Track::Ignore {
            dup.reset();
        }
        let end = walk_trie(d, at, self, 0, depth, track, slots, st, dup)?;
        let keep = match &self.pred {
            Some(p) => Found { d, slots, st: *st }.test(p)?,
            None => true,
        };
        Some((end, keep))
    }

    /// Runs the plan on one document. With `lazy`, a whole document is checked for clean text
    /// only after it passes the test, which pays off when few do.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &self,
        out: &mut Vec<u8>,
        slots: &mut [Span],
        dup: &mut Dup,
        d: &[u8],
        at: usize,
        f: &Format,
        lazy: bool,
    ) -> Hit {
        let lazy = lazy
            && matches!(self.emit, Emit::Whole)
            && self.pred.is_some()
            && f.compact
            && !f.sorted;
        let track = if lazy { Track::Ignore } else { self.track };
        let mut st = WALK;
        let (end, keep) = self.matches(d, at, 0, track, slots, &mut st, dup)?;
        if !keep {
            return Some(Step::Skipped { end });
        }
        if lazy {
            return identity::compact(out, dup, d, at, false, f.style);
        }
        let found = Found { d, slots, st };
        found.emit(out, dup, Span { start: at, end }, &self.emit, f, 0)
    }
}
