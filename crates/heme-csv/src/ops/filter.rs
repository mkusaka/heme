//! Numbers, predicates, and the pass of `filter` over input without quotes.
use super::plain::{append_plain, target_field};
use crate::fault::{Res, usage};
use crate::out::{Out, copy_into, has_any};
use heme_csv::simd::{U8x64, below};
use heme_csv::{self as csv, Options};
use memchr::memmem::Finder;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Eq,
    Ne,
    Contains,
    Gt,
    Lt,
    Ge,
    Le,
}

impl Op {
    pub fn parse(op: &str) -> Res<Op> {
        Ok(match op {
            "==" => Op::Eq,
            "!=" => Op::Ne,
            "contains" => Op::Contains,
            ">" => Op::Gt,
            "<" => Op::Lt,
            ">=" => Op::Ge,
            "<=" => Op::Le,
            _ => {
                return usage(format!(
                    "unknown operator '{op}' (expected ==, !=, contains, >, <, >=, or <=)"
                ));
            }
        })
    }

    #[inline(always)]
    fn holds(self, order: Ordering) -> bool {
        match self {
            Op::Eq => order.is_eq(),
            Op::Ne => order.is_ne(),
            Op::Contains => false,
            Op::Gt => order.is_gt(),
            Op::Lt => order.is_lt(),
            Op::Ge => order.is_ge(),
            Op::Le => order.is_le(),
        }
    }
}

/// An exact integer or a finite double.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Int(i64),
    Float(f64),
}

/// Exact powers of ten.
const POW10: [f64; 16] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

/// A decimal integer with an optional sign.
pub fn parse_int(s: &[u8]) -> Option<i64> {
    std::str::from_utf8(s).ok()?.parse().ok()
}

impl Number {
    /// A signed decimal, optionally with a fraction or exponent. Blanks, `inf`,
    /// `nan` and overflowing values are not numbers.
    #[inline]
    pub fn parse(s: &[u8]) -> Option<Number> {
        let (neg, body) = match s {
            [b'-', rest @ ..] => (true, rest),
            [b'+', rest @ ..] => (false, rest),
            _ => (false, s),
        };
        if body.len() > 16 {
            return Number::slow(s);
        }
        let (mut n, mut point, mut digits) = (0i64, None, 0);
        for (i, b) in body.iter().enumerate() {
            match b {
                b'0'..=b'9' => {
                    n = n.wrapping_mul(10) + i64::from(b - b'0');
                    digits += 1;
                }
                b'.' if point.is_none() => point = Some(i),
                b'e' | b'E' => return Number::slow(s),
                _ => return None,
            }
        }
        if digits == 0 {
            return None;
        }
        if digits > 15 {
            return Number::slow(s);
        }
        Some(match point {
            None => Number::Int(if neg { -n } else { n }),
            // Both operands are exact, so the quotient is correctly rounded.
            Some(p) => {
                let v = n as f64 / POW10[body.len() - 1 - p];
                Number::Float(if neg { 0.0 - v } else { v })
            }
        })
    }

    #[cold]
    fn slow(s: &[u8]) -> Option<Number> {
        if let Some(n) = parse_int(s) {
            return Some(Number::Int(n));
        }
        let known = |b: &u8| matches!(b, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-');
        if !s.iter().all(known) {
            return None;
        }
        let v: f64 = std::str::from_utf8(s).ok()?.parse().ok()?;
        v.is_finite().then_some(Number::Float(v))
    }

    /// Exact order; an integer is never rounded to compare it.
    pub fn cmp(self, other: Number) -> Ordering {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a.cmp(&b),
            (Number::Float(a), Number::Float(b)) => a.partial_cmp(&b).expect("finite"),
            (Number::Int(a), Number::Float(b)) => cmp_int(a, b),
            (Number::Float(a), Number::Int(b)) => cmp_int(b, a).reverse(),
        }
    }
}

fn cmp_int(a: i64, b: f64) -> Ordering {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    if b < -LIMIT {
        return Ordering::Greater;
    }
    if b >= LIMIT {
        return Ordering::Less;
    }
    let whole = b.trunc();
    a.cmp(&(whole as i64))
        .then_with(|| whole.partial_cmp(&b).expect("finite"))
}

#[cold]
fn parse_f64_slow(s: &[u8]) -> f64 {
    match Number::parse(s) {
        Some(Number::Int(n)) => n as f64,
        Some(Number::Float(v)) => v,
        None => f64::NAN,
    }
}

/// `Number::parse` as a double, or NaN.
#[inline(always)]
pub fn parse_f64(s: &[u8]) -> f64 {
    let (neg, body) = match s {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, s),
    };
    if !(1..=15).contains(&body.len()) {
        return if body.is_empty() {
            f64::NAN
        } else {
            parse_f64_slow(s)
        };
    }
    let (mut n, mut point) = (0i64, None);
    for (i, b) in body.iter().enumerate() {
        let d = b.wrapping_sub(b'0');
        if d <= 9 {
            n = n * 10 + i64::from(d);
        } else if *b == b'.' && point.is_none() {
            point = Some(i);
        } else if matches!(b, b'e' | b'E') {
            return parse_f64_slow(s);
        } else {
            return f64::NAN;
        }
    }
    let v = match point {
        Some(_) if body.len() == 1 => return f64::NAN,
        Some(p) => n as f64 / POW10[(body.len() - 1 - p) & 15],
        None => n as f64,
    };
    if neg { 0.0 - v } else { v }
}

/// `OP VAL`, prepared.
pub struct Predicate {
    pub op: Op,
    pub value: Vec<u8>,
    number: Option<Number>,
    /// `number` when comparing doubles decides exactly.
    double: Option<f64>,
    finder: Finder<'static>,
    has_quote: bool,
    /// Whether a missing or empty field matches.
    pub matches_empty: bool,
    scratch: Vec<u8>,
}

impl Predicate {
    pub fn new(op: Op, value: &str, quote: u8) -> Predicate {
        let value = value.as_bytes();
        let number = Number::parse(value);
        // Fields of up to 15 characters are exact as doubles, and so are these.
        let exact = -(1 << 53)..=1 << 53;
        let mut p = Predicate {
            op,
            value: value.to_vec(),
            number,
            double: match number {
                _ if matches!(op, Op::Eq | Op::Ne | Op::Contains) => None,
                Some(Number::Float(v)) => Some(v),
                Some(Number::Int(n)) if exact.contains(&n) => Some(n as f64),
                _ => None,
            },
            finder: Finder::new(value).into_owned(),
            has_quote: value.contains(&quote),
            matches_empty: false,
            scratch: vec![],
        };
        p.matches_empty = p.matches(b"");
        p
    }

    #[inline]
    fn contains(&self, field: &[u8]) -> bool {
        let n = self.value.len();
        match self.value.as_slice() {
            [] => true,
            [b] => has_any(field, *b, *b, *b),
            _ => field.len() >= n && self.finder.find(field).is_some(),
        }
    }

    #[cold]
    fn compare(&self, field: &[u8]) -> bool {
        match self.number {
            None => self.op.holds(field.cmp(&self.value)),
            Some(n) => Number::parse(field).is_some_and(|x| self.op.holds(x.cmp(n))),
        }
    }

    /// Tests a decoded field.
    #[inline(always)]
    pub fn matches(&self, field: &[u8]) -> bool {
        if let Some(want) = self.double
            && field.len() <= 15
        {
            let x = parse_f64(field);
            return match self.op {
                Op::Gt => x > want,
                Op::Ge => x >= want,
                Op::Lt => x < want,
                _ => x <= want,
            };
        }
        match self.op {
            Op::Eq => field == self.value,
            Op::Ne => field != self.value,
            Op::Contains => self.contains(field),
            _ => self.compare(field),
        }
    }

    /// Tests a raw field with doubled quotes.
    pub fn matches_escaped(&mut self, field: &[u8], o: &Options) -> bool {
        if !self.has_quote && matches!(self.op, Op::Eq | Op::Ne) {
            // The field has a quote and the value has none.
            return self.op == Op::Ne;
        }
        let mut scratch = std::mem::take(&mut self.scratch);
        csv::unescape_into(field, o, 0, field.len(), &mut scratch);
        let hit = self.matches(&scratch);
        self.scratch = scratch;
        hit
    }
}

/// The records of a chunk that were kept but not copied yet.
struct Kept<'a> {
    data: &'a [u8],
    to: &'a mut [u8],
    at: usize,
    /// Adjacent records are copied together.
    run: Option<usize>,
    crlf: bool,
}

impl Kept<'_> {
    #[inline(always)]
    fn row(&mut self, first: usize, stop: usize, keep: bool) {
        if self.crlf {
            if keep {
                self.at = copy_into(self.to, self.at, &self.data[first..stop]);
                self.to[self.at] = b'\n';
                self.at += 1;
            }
        } else if keep {
            self.run.get_or_insert(first);
        } else {
            self.end_run(first);
        }
    }

    #[inline(always)]
    fn end_run(&mut self, end: usize) {
        if let Some(from) = self.run.take() {
            let n = end - from;
            self.to[self.at..self.at + n].copy_from_slice(&self.data[from..end]);
            self.at += n;
        }
    }
}

/// Finds the value first and only then the records around it. Returns how much
/// of `data` is done; the rest has too many hits for this.
fn filter_sparse(
    data: &[u8],
    o: &Options,
    crlf: bool,
    col: usize,
    p: &Predicate,
    out: &mut Out,
) -> usize {
    let (n, is_eq) = (data.len(), p.op == Op::Eq);
    let m = p.value.len();
    let (mut at, mut done, mut hits, mut back) = (0, 0, 0, 0);
    while at < n {
        let Some(hit) = p.finder.find(&data[at..]).map(|i| at + i) else {
            break;
        };
        hits += 1;
        if hits >= 24 && hits * 342 > hit {
            return done;
        }
        let after = hit + m;
        if is_eq {
            let ends = |b: u8| b == o.delimiter || b == b'\n' || crlf && b == b'\r';
            let starts = match (col, hit.checked_sub(1)) {
                (0, None) => true,
                (0, Some(i)) => data[i] == b'\n',
                (_, None) => false,
                (_, Some(i)) => data[i] == o.delimiter,
            };
            if !starts || !ends(data[after]) {
                at = hit + 1;
                continue;
            }
        }
        let (mut start, mut delims) = (hit, 0);
        if col > 0 || !is_eq {
            while start > done && data[start - 1] != b'\n' && delims <= col {
                start -= 1;
                delims += usize::from(data[start] == o.delimiter);
            }
            // Long records with many hits would make this quadratic.
            back += hit - start;
            if back >= 8192 {
                return done;
            }
        }
        if delims < col {
            at = hit + 1;
            continue;
        }
        let end = memchr::memchr(b'\n', &data[after..]).map_or(n, |i| after + i + 1);
        if delims == col {
            let text = &data[start..end];
            match text.strip_suffix(b"\r\n") {
                Some(text) if crlf => {
                    out.append(text);
                    out.push(b'\n');
                }
                _ => out.append(text),
            }
            done = end;
        }
        at = end;
    }
    n
}

/// Filters whole lines without quotes and with either only LFs or only CRLFs.
pub fn filter_plain(
    data: &[u8],
    o: &Options,
    crlf: bool,
    col: usize,
    p: &Predicate,
    out: &mut Out,
) {
    let search = matches!(p.op, Op::Eq | Op::Contains);
    if (search || p.op == Op::Ne) && has_any(&p.value, o.delimiter, b'\n', b'\r') {
        // No field can contain this value.
        if p.op == Op::Ne {
            append_plain(out, data, crlf, None);
        }
        return;
    }
    let mut from = 0;
    if search && !p.matches_empty && p.value.len() >= 2 {
        from = filter_sparse(data, o, crlf, col, p, out);
        if from == data.len() {
            return;
        }
    }
    let end = data.len();
    out.ensure(end - from);
    let mut kept = Kept {
        data,
        to: &mut out.buf[out.len..],
        at: 0,
        run: None,
        crlf,
    };
    let (mut first, mut start, mut at, mut base) = (from, from, 0, from);
    let mut keep = p.matches_empty;
    macro_rules! end_row {
        ($stop:expr) => {{
            let lf = $stop;
            let stop = lf - usize::from(crlf && lf > first && data[lf - 1] == b'\r');
            if first < stop && at == col {
                keep = p.matches(&data[start..stop]);
            }
            kept.row(first, stop, keep);
            first = lf + 1;
            start = first;
            at = 0;
            keep = p.matches_empty;
        }};
    }
    while base + 64 <= end {
        let v = U8x64::load(data, base);
        let (mut delims, mut ends) = (v.eq(o.delimiter).bitmask(), v.eq(b'\n').bitmask());
        while ends != 0 {
            let bit = ends.trailing_zeros() as usize;
            ends &= ends - 1;
            let d = delims & below(bit);
            delims &= !below(bit);
            if let Some((lo, hi)) = target_field(base, d, col, &mut at, &mut start) {
                keep = p.matches(&data[lo..hi]);
            }
            end_row!(base + bit);
        }
        if let Some((lo, hi)) = target_field(base, delims, col, &mut at, &mut start) {
            keep = p.matches(&data[lo..hi]);
        }
        base += 64;
    }
    while base < end {
        if data[base] == o.delimiter {
            if at == col {
                keep = p.matches(&data[start..base]);
            }
            at += 1;
            start = base + 1;
        } else if data[base] == b'\n' {
            end_row!(base);
        }
        base += 1;
    }
    kept.end_run(end);
    let n = kept.at;
    out.len += n;
}
