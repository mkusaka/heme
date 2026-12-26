//! GNU sed BRE/ERE in the C locale (byte oriented).
//!
//! Patterns become a small AST. Without backreferences it runs on `regex-automata`; with them it
//! runs on the budgeted backtracking VM in `backtrack.rs`. Spans are POSIX leftmost-longest: a
//! leftmost-first search finds the start, and a longest-match DFA fixes the end when it can differ.
use crate::backtrack::{Limit, Program};
use crate::err::{Res, SedError};
use memchr::memmem;
use regex_automata::hybrid::dfa::{Cache as DfaCache, DFA};
use regex_automata::meta::{self, Regex as Meta};
use regex_automata::nfa::thompson;
use regex_automata::util::captures::Captures;
use regex_automata::{Anchored, Input, MatchKind};
use regex_syntax::hir::{
    Capture, Class, ClassBytes, ClassBytesRange, Hir, Look, Repetition as HirRepetition,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Bre,
    Ere,
}

#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub icase: bool,
    pub multiline: bool,
    pub null_data: bool,
    pub posix: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ByteSet([u64; 4]);

impl ByteSet {
    pub fn one(b: u8) -> Self {
        let mut s = Self::default();
        s.add(b);
        s
    }
    pub fn all() -> Self {
        Self([u64::MAX; 4])
    }
    pub fn add(&mut self, b: u8) {
        self.0[usize::from(b >> 6)] |= 1 << (b & 63);
    }
    pub fn remove(&mut self, b: u8) {
        self.0[usize::from(b >> 6)] &= !(1 << (b & 63));
    }
    pub fn range(&mut self, lo: u8, hi: u8) {
        (lo..=hi).for_each(|b| self.add(b));
    }
    #[inline]
    pub fn has(&self, b: u8) -> bool {
        self.0[usize::from(b >> 6)] >> (b & 63) & 1 != 0
    }
    pub fn negate(&mut self) {
        self.0.iter_mut().for_each(|w| *w = !*w);
    }
    fn union(&mut self, o: &Self) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a |= b);
    }
    fn disjoint(&self, o: &Self) -> bool {
        self.0.iter().zip(o.0).all(|(a, b)| a & b == 0)
    }
    /// The member, when the set holds exactly one byte.
    fn single(&self) -> Option<u8> {
        if self.0.iter().map(|w| w.count_ones()).sum::<u32>() != 1 {
            return None;
        }
        (0..=255).find(|b| self.has(*b))
    }
    fn fold(&mut self) {
        for up in b'A'..=b'Z' {
            let lo = up + 32;
            if self.has(up) || self.has(lo) {
                self.add(up);
                self.add(lo);
            }
        }
    }
    fn word() -> Self {
        let mut s = Self::one(b'_');
        s.range(b'0', b'9');
        s.range(b'A', b'Z');
        s.range(b'a', b'z');
        s
    }
    fn space() -> Self {
        let mut s = Self::one(b' ');
        s.range(9, 13);
        s
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assert {
    Start,
    End,
    LineStart,
    LineEnd,
    Word,
    NotWord,
    WordStart,
    WordEnd,
    /// Whether the previous (`Before`) or next (`After`) byte is a word byte. Only the
    /// backtracking engine uses these.
    Before(bool),
    After(bool),
}

#[derive(Debug)]
pub enum Node {
    Set(ByteSet),
    Assert(Assert),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        min: u32,
        max: Option<u32>,
        node: Box<Node>,
    },
    Group(u32, Box<Node>),
    Backref(u8),
}

// ---- GNU one-byte escapes ---------------------------------------------------

/// Whether `\c\<LF>` is accepted. a/i/c text and bracket expressions reject it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EscapedLf {
    Allow,
    Reject,
}

/// Decodes the escape at `i`, just past its backslash, as `(value, next index)`.
pub fn gnu_escape(raw: &[u8], i: usize, lf: EscapedLf) -> Res<Option<(u8, usize)>> {
    let Some(&c) = raw.get(i) else {
        return Ok(None);
    };
    let digits = |radix: u32, max: usize| {
        let mut v = 0u32;
        let mut j = i + 1;
        while j < raw.len() && j <= i + max {
            let Some(d) = char::from(raw[j]).to_digit(radix) else {
                break;
            };
            v = (v * radix + d) % 256;
            j += 1;
        }
        (j > i + 1).then_some((v as u8, j))
    };
    Ok(match c {
        b'a' => Some((7, i + 1)),
        b'f' => Some((12, i + 1)),
        b'n' => Some((b'\n', i + 1)),
        b'r' => Some((b'\r', i + 1)),
        b't' => Some((b'\t', i + 1)),
        b'v' => Some((11, i + 1)),
        b'\\' => Some((b'\\', i + 1)),
        b'x' => digits(16, 2),
        b'o' => digits(8, 3),
        b'd' => digits(10, 3),
        b'c' => match (raw.get(i + 1), raw.get(i + 2)) {
            (None, _) | (Some(b'\\'), None) => None,
            (Some(b'\\'), Some(b'\\')) => Some((b'\\' ^ 64, i + 3)),
            (Some(b'\\'), Some(b'\n')) if lf == EscapedLf::Allow => Some((b'\n' ^ 64, i + 3)),
            (Some(b'\\'), _) => {
                return Err(SedError::usage("recursive escaping after \\c not allowed"));
            }
            (Some(a), _) => Some((a.to_ascii_uppercase() ^ 64, i + 2)),
        },
        _ => None,
    })
}

// ---- Parser -----------------------------------------------------------------

const UNMATCHED_BRACKET: &str = "Unmatched [, [^, [:, [., or [=";
const BAD_PRECEDING: &str = "Invalid preceding regular expression";
const INVALID: &str = "Invalid regular expression";

fn bad<T>(m: &str) -> Res<T> {
    Err(SedError::usage(m))
}

fn posix_class(name: &[u8]) -> Option<ByteSet> {
    let mut s = ByteSet::default();
    match name {
        b"alnum" => {
            s = ByteSet::word();
            s.remove(b'_');
        }
        b"alpha" => {
            s.range(b'A', b'Z');
            s.range(b'a', b'z');
        }
        b"blank" => {
            s.add(9);
            s.add(32);
        }
        b"cntrl" => {
            s.range(0, 31);
            s.add(127);
        }
        b"digit" => s.range(b'0', b'9'),
        b"graph" => s.range(33, 126),
        b"lower" => s.range(b'a', b'z'),
        b"print" => s.range(32, 126),
        b"punct" => {
            s.range(33, 47);
            s.range(58, 64);
            s.range(91, 96);
            s.range(123, 126);
        }
        b"space" => s = ByteSet::space(),
        b"upper" => s.range(b'A', b'Z'),
        b"xdigit" => {
            s.range(b'0', b'9');
            s.range(b'A', b'F');
            s.range(b'a', b'f');
        }
        _ => return None,
    }
    Some(s)
}

enum ClassAtom {
    Byte(u8),
    Class(ByteSet),
}

fn class_atom(raw: &[u8], i: usize, f: Flags) -> Res<(ClassAtom, usize)> {
    let Some(&b) = raw.get(i) else {
        return bad(UNMATCHED_BRACKET);
    };
    if b == b'['
        && let Some(&kind @ (b':' | b'.' | b'=')) = raw.get(i + 1)
    {
        let body = &raw[i + 2..];
        let Some(n) = body.windows(2).position(|w| w == [kind, b']']) else {
            return bad(UNMATCHED_BRACKET);
        };
        let next = i + 2 + n + 2;
        if kind == b':' {
            return match posix_class(&body[..n]) {
                Some(s) => Ok((ClassAtom::Class(s), next)),
                None => bad("Invalid character class name"),
            };
        }
        if n != 1 {
            return bad("Invalid collation character");
        }
        return Ok((ClassAtom::Byte(body[0]), next));
    }
    if b == b'\\' {
        if i + 1 >= raw.len() {
            return bad(UNMATCHED_BRACKET);
        }
        if !f.posix
            && let Some((v, next)) = gnu_escape(raw, i + 1, EscapedLf::Reject)?
        {
            return Ok((ClassAtom::Byte(v), next));
        }
    }
    Ok((ClassAtom::Byte(b), i + 1))
}

/// Reads the `[...]` at `start`; returns its set and the index past the closing bracket.
fn bracket(raw: &[u8], start: usize, f: Flags) -> Res<(ByteSet, usize)> {
    let mut i = start + 1;
    let neg = raw.get(i) == Some(&b'^');
    i += usize::from(neg);
    let first = i;
    let mut set = ByteSet::default();
    let range_follows =
        |at: usize| raw.get(at) == Some(&b'-') && raw.get(at + 1).is_some_and(|b| *b != b']');
    loop {
        match raw.get(i) {
            None => return bad(UNMATCHED_BRACKET),
            Some(b']') if i > first => break,
            _ => {}
        }
        let (atom, next) = class_atom(raw, i, f)?;
        i = next;
        match atom {
            ClassAtom::Class(c) => {
                set.union(&c);
                if range_follows(i) {
                    return bad("Invalid range end");
                }
            }
            ClassAtom::Byte(lo) if range_follows(i) => {
                let (hi, next) = match class_atom(raw, i + 1, f)? {
                    (ClassAtom::Byte(hi), next) if lo <= hi => (hi, next),
                    _ => return bad("Invalid range end"),
                };
                set.range(lo, hi);
                i = next;
            }
            ClassAtom::Byte(b) => set.add(b),
        }
    }
    if f.icase {
        set.fold();
    }
    if neg {
        set.negate();
        if f.multiline {
            set.remove(b'\n');
        }
    }
    Ok((set, i + 1))
}

/// Reads the body of `\{m,n\}` or `{m,n}`.
fn interval(raw: &[u8], i: usize, bre: bool) -> Res<(u32, Option<u32>, usize)> {
    let mut j = i + if bre { 2 } else { 1 };
    let number = |j: &mut usize| {
        let from = *j;
        let mut v = 0u32;
        while let Some(d @ b'0'..=b'9') = raw.get(*j) {
            if v < 100_000_000 {
                v = v * 10 + u32::from(d - b'0');
            }
            *j += 1;
        }
        (*j > from).then_some(v)
    };
    let min = number(&mut j);
    let comma = raw.get(j) == Some(&b',');
    let max = if comma {
        j += 1;
        number(&mut j)
    } else {
        None
    };
    let close: &[u8] = if bre { b"\\}" } else { b"}" };
    if !raw[j.min(raw.len())..].starts_with(close) {
        return bad("Unmatched \\{");
    }
    if (min.is_none() && !comma) || matches!((min, max), (Some(a), Some(b)) if a > b) {
        return bad("Invalid content of \\{\\}");
    }
    let lo = min.unwrap_or(0);
    let hi = if comma { max } else { Some(lo) };
    Ok((lo, hi, j + close.len()))
}

struct Frame {
    group: u32,
    alts: Vec<Node>,
    items: Vec<Node>,
}

impl Frame {
    fn new(group: u32) -> Self {
        Self {
            group,
            alts: vec![],
            items: vec![],
        }
    }
    fn finish(mut self) -> Node {
        let last = concat(self.items);
        if self.alts.is_empty() {
            return last;
        }
        self.alts.push(last);
        Node::Alt(self.alts)
    }
}

fn concat(mut v: Vec<Node>) -> Node {
    if v.len() == 1 {
        v.pop().unwrap()
    } else {
        Node::Concat(v)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Prev {
    BranchStart,
    Anchor,
    Quant,
    Atom,
}

struct Parsed {
    root: Node,
    groups: u32,
    backref: bool,
}

/// Whether a BRE `$` at `i` is an end anchor.
fn at_end(raw: &[u8], i: usize) -> bool {
    let rest = &raw[i + 1..];
    rest.is_empty() || rest.starts_with(b"\\)") || rest.starts_with(b"\\|")
}

fn parse(raw: &[u8], dialect: Dialect, f: Flags) -> Res<Parsed> {
    let bre = dialect == Dialect::Bre;
    let line = f.multiline && !f.null_data;
    let mut stack: Vec<Frame> = vec![];
    let mut cur = Frame::new(0);
    let mut prev = Prev::BranchStart;
    let (mut groups, mut backref) = (0, false);
    let mut i = 0;
    let literal = |b: u8| {
        let mut s = ByteSet::one(b);
        if f.icase {
            s.fold();
        }
        Node::Set(s)
    };
    let quantify = |cur: &mut Frame, min, max| {
        let node = Box::new(cur.items.pop().unwrap());
        cur.items.push(Node::Repeat { min, max, node });
    };
    #[derive(PartialEq)]
    enum Tok {
        Open,
        Close,
        Bar,
        Brace,
        Plus,
        Question,
        Star,
        Other,
    }
    while i < raw.len() {
        let b = raw[i];
        let next = raw.get(i + 1).copied();
        // Normalize the operator spelling of the two dialects.
        let (tok, width) = if bre && b == b'\\' {
            let t = match next {
                Some(b'(') => Tok::Open,
                Some(b')') => Tok::Close,
                Some(b'{') => Tok::Brace,
                Some(b'|') if !f.posix => Tok::Bar,
                Some(b'+') if !f.posix => Tok::Plus,
                Some(b'?') if !f.posix => Tok::Question,
                _ => Tok::Other,
            };
            (t, 2)
        } else {
            let t = match b {
                b'*' => Tok::Star,
                b'(' if !bre => Tok::Open,
                b')' if !bre => Tok::Close,
                b'|' if !bre => Tok::Bar,
                b'{' if !bre => Tok::Brace,
                b'+' if !bre => Tok::Plus,
                b'?' if !bre => Tok::Question,
                _ => Tok::Other,
            };
            (t, 1)
        };
        let leading = matches!(prev, Prev::BranchStart | Prev::Anchor);
        match tok {
            Tok::Open => {
                groups += 1;
                stack.push(std::mem::replace(&mut cur, Frame::new(groups)));
                prev = Prev::BranchStart;
                i += width;
                continue;
            }
            Tok::Close => {
                let Some(outer) = stack.pop() else {
                    return bad("Unmatched ) or \\)");
                };
                let done = std::mem::replace(&mut cur, outer);
                let g = done.group;
                cur.items.push(Node::Group(g, Box::new(done.finish())));
                prev = Prev::Atom;
                i += width;
                continue;
            }
            Tok::Bar => {
                let items = std::mem::take(&mut cur.items);
                cur.alts.push(concat(items));
                prev = Prev::BranchStart;
                i += width;
                continue;
            }
            Tok::Brace => {
                if leading || (bre && prev == Prev::Quant) {
                    return bad(BAD_PRECEDING);
                }
                let (min, max, end) = interval(raw, i, bre)?;
                quantify(&mut cur, min, max);
                prev = Prev::Quant;
                i = end;
                continue;
            }
            Tok::Plus | Tok::Question => {
                if leading && !bre {
                    return bad(BAD_PRECEDING);
                }
                if leading {
                    cur.items.push(literal(raw[i + 1]));
                    prev = Prev::Atom;
                } else {
                    if tok == Tok::Plus {
                        quantify(&mut cur, 1, None);
                    } else {
                        quantify(&mut cur, 0, Some(1));
                    }
                    prev = Prev::Quant;
                }
                i += width;
                continue;
            }
            Tok::Star if !(bre && leading) => {
                if leading || (bre && prev == Prev::Quant) {
                    return bad(BAD_PRECEDING);
                }
                quantify(&mut cur, 0, None);
                prev = Prev::Quant;
                i += 1;
                continue;
            }
            Tok::Star | Tok::Other => {}
        }
        let (node, end) = match b {
            b'[' => {
                let (s, end) = bracket(raw, i, f)?;
                (Node::Set(s), end)
            }
            b'.' => {
                let mut s = ByteSet::all();
                if f.multiline {
                    s.remove(b'\n');
                }
                (Node::Set(s), i + 1)
            }
            b'\\' => {
                let Some(c) = next else {
                    return bad("Trailing backslash");
                };
                if let b'1'..=b'9' = c {
                    if groups < u32::from(c - b'0') {
                        return bad("Invalid back reference");
                    }
                    backref = true;
                    (Node::Backref(c - b'0'), i + 2)
                } else if let Some((v, end)) = gnu_escape(raw, i + 1, EscapedLf::Allow)? {
                    (literal(v), end)
                } else {
                    let negated = |mut s: ByteSet| {
                        s.negate();
                        Node::Set(s)
                    };
                    let n = match c {
                        b'w' => Node::Set(ByteSet::word()),
                        b'W' => negated(ByteSet::word()),
                        b's' => Node::Set(ByteSet::space()),
                        b'S' => negated(ByteSet::space()),
                        b'b' => Node::Assert(Assert::Word),
                        b'B' => Node::Assert(Assert::NotWord),
                        b'<' => Node::Assert(Assert::WordStart),
                        b'>' => Node::Assert(Assert::WordEnd),
                        b'`' => Node::Assert(Assert::Start),
                        b'\'' => Node::Assert(Assert::End),
                        _ => literal(c),
                    };
                    (n, i + 2)
                }
            }
            b'^' if !bre || prev == Prev::BranchStart => {
                let a = if line {
                    Assert::LineStart
                } else {
                    Assert::Start
                };
                cur.items.push(Node::Assert(a));
                prev = Prev::Anchor;
                i += 1;
                continue;
            }
            b'$' if !bre || at_end(raw, i) => {
                let a = if line { Assert::LineEnd } else { Assert::End };
                (Node::Assert(a), i + 1)
            }
            _ => (literal(b), i + 1),
        };
        cur.items.push(node);
        prev = Prev::Atom;
        i = end;
    }
    if !stack.is_empty() {
        return bad("Unmatched ( or \\(");
    }
    Ok(Parsed {
        root: cur.finish(),
        groups,
        backref,
    })
}

// ---- Pattern analysis -------------------------------------------------------

/// Unrolled node estimate, computed the way Blood does so the same patterns are refused.
fn cost(n: &Node) -> u64 {
    match n {
        Node::Set(_) | Node::Assert(_) | Node::Backref(_) => 1,
        Node::Group(_, b) => cost(b).saturating_add(2),
        Node::Concat(v) => v.iter().fold(0, |a, x| a.saturating_add(cost(x))),
        Node::Alt(v) => v
            .iter()
            .fold(v.len() as u64 - 1, |a, x| a.saturating_add(cost(x))),
        Node::Repeat { max: Some(0), .. } => 0,
        Node::Repeat { min, max, node } => {
            let c = cost(node).max(1);
            match max {
                None => (u64::from(*min) + 1).saturating_mul(c).saturating_add(1),
                Some(m) => u64::from(*min)
                    .saturating_mul(c)
                    .saturating_add(u64::from(m - min).saturating_mul(c + 1)),
            }
        }
    }
}

/// Parenthesis depth; a stacked quantifier counts as one more level.
fn depth(n: &Node) -> u32 {
    match n {
        Node::Set(_) | Node::Assert(_) | Node::Backref(_) => 0,
        Node::Group(_, b) => depth(b) + 1,
        Node::Concat(v) | Node::Alt(v) => v.iter().map(depth).max().unwrap_or(0),
        Node::Repeat { node, .. } => depth(node) + u32::from(matches!(**node, Node::Repeat { .. })),
    }
}

/// `(first-byte set, may match empty, fixed length)`.
fn shape(n: &Node) -> (ByteSet, bool, Option<u64>) {
    match n {
        Node::Set(s) => (*s, false, Some(1)),
        Node::Assert(_) => (ByteSet::default(), true, Some(0)),
        Node::Backref(_) => (ByteSet::all(), true, None),
        Node::Group(_, b) => shape(b),
        Node::Concat(v) => {
            let (mut first, mut empty, mut len) = (ByteSet::default(), true, Some(0u64));
            for x in v {
                let (f, e, l) = shape(x);
                if empty {
                    first.union(&f);
                }
                empty &= e;
                len = len.zip(l).and_then(|(a, b)| a.checked_add(b));
            }
            (first, empty, len)
        }
        Node::Alt(v) => {
            let (mut first, mut empty) = (ByteSet::default(), false);
            let mut lens = vec![];
            for x in v {
                let (f, e, l) = shape(x);
                first.union(&f);
                empty |= e;
                lens.push(l);
            }
            let len = lens[0].filter(|_| lens.iter().all(|l| *l == lens[0]));
            (first, empty, len)
        }
        Node::Repeat { min, max, node } => {
            let (f, e, l) = shape(node);
            let len = l.filter(|_| *max == Some(*min));
            (
                f,
                e || *min == 0,
                len.and_then(|l| l.checked_mul(u64::from(*min))),
            )
        }
    }
}

/// Whether the leftmost-first match is provably the longest one too.
fn greedy_is_longest(n: &Node) -> bool {
    let mut n = n;
    while let Node::Group(_, b) = n {
        n = b;
    }
    if shape(n).2.is_some() {
        return true;
    }
    let one = std::slice::from_ref(n);
    let items = match n {
        Node::Concat(v) => &v[..],
        _ => one,
    };
    // Going right to left, every variable item must repeat one byte set that cannot be confused
    // with whatever follows it.
    let (mut first, mut empty, mut fixed) = (ByteSet::default(), true, true);
    for item in items.iter().rev() {
        let mut x = item;
        while let Node::Group(_, b) = x {
            x = b;
        }
        let (f, e, len) = shape(x);
        if len.is_none() {
            let Node::Repeat { node, .. } = x else {
                return false;
            };
            let mut body = &**node;
            while let Node::Group(_, b) = body {
                body = b;
            }
            let Node::Set(s) = body else { return false };
            if !fixed && !s.disjoint(&first) {
                return false;
            }
            fixed = false;
        }
        if e {
            first.union(&f);
        } else {
            first = f;
        }
        empty &= e;
    }
    let _ = empty;
    true
}

fn to_hir(n: &Node) -> Hir {
    match n {
        Node::Set(s) => {
            let mut ranges = vec![];
            let mut b = 0u16;
            while b < 256 {
                let lo = b;
                while b < 256 && s.has(b as u8) {
                    b += 1;
                }
                if b > lo {
                    ranges.push(ClassBytesRange::new(lo as u8, (b - 1) as u8));
                }
                b += 1;
            }
            Hir::class(Class::Bytes(ClassBytes::new(ranges)))
        }
        Node::Assert(a) => Hir::look(match a {
            Assert::Start => Look::Start,
            Assert::End => Look::End,
            Assert::LineStart => Look::StartLF,
            Assert::LineEnd => Look::EndLF,
            Assert::Word => Look::WordAscii,
            Assert::NotWord => Look::WordAsciiNegate,
            Assert::WordStart => Look::WordStartAscii,
            Assert::WordEnd => Look::WordEndAscii,
            Assert::Before(_) | Assert::After(_) => unreachable!("only the backtracking engine"),
        }),
        Node::Concat(v) => Hir::concat(v.iter().map(to_hir).collect()),
        Node::Alt(v) => Hir::alternation(v.iter().map(to_hir).collect()),
        Node::Repeat { min, max, node } => Hir::repetition(HirRepetition {
            min: *min,
            max: *max,
            greedy: true,
            sub: Box::new(to_hir(node)),
        }),
        Node::Group(i, b) => Hir::capture(Capture {
            index: *i,
            name: None,
            sub: Box::new(to_hir(b)),
        }),
        Node::Backref(_) => unreachable!("backreferences use the backtracking engine"),
    }
}

/// Rewrites the pattern to run over a whole buffer of lines without crossing a separator, so a
/// hit lies in exactly the lines the per-line pattern matches.
fn to_buffer(n: &Node, sep: u8) -> Option<Node> {
    Some(match n {
        Node::Set(s) => {
            let mut s = *s;
            s.remove(sep);
            Node::Set(s)
        }
        // Line anchors in regex-automata are fixed to LF, so NUL-separated input gives up here.
        Node::Assert(Assert::Start | Assert::LineStart) if sep == b'\n' => {
            Node::Assert(Assert::LineStart)
        }
        Node::Assert(Assert::End | Assert::LineEnd) if sep == b'\n' => {
            Node::Assert(Assert::LineEnd)
        }
        Node::Assert(Assert::Start | Assert::End | Assert::LineStart | Assert::LineEnd) => {
            return None;
        }
        Node::Assert(a) => Node::Assert(*a),
        Node::Concat(v) => {
            Node::Concat(v.iter().map(|x| to_buffer(x, sep)).collect::<Option<_>>()?)
        }
        Node::Alt(v) => Node::Alt(v.iter().map(|x| to_buffer(x, sep)).collect::<Option<_>>()?),
        Node::Repeat { min, max, node } => Node::Repeat {
            min: *min,
            max: *max,
            node: Box::new(to_buffer(node, sep)?),
        },
        Node::Group(i, b) => Node::Group(*i, Box::new(to_buffer(b, sep)?)),
        Node::Backref(_) => return None,
    })
}

/// The bytes, when the whole pattern is a literal string.
fn literal_of(n: &Node) -> Option<Vec<u8>> {
    match n {
        Node::Set(s) => s.single().map(|b| vec![b]),
        Node::Concat(v) if !v.is_empty() => v
            .iter()
            .map(|x| match x {
                Node::Set(s) => s.single(),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

// ---- Searching --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

/// A replacement can only name `\0`..`\9`.
pub type Caps = [Option<Span>; 10];

struct Longest {
    dfa: DFA,
    cache: DfaCache,
}

struct Automaton {
    meta: Meta,
    longest: Option<Longest>,
    caps: Captures,
    /// `(?:RE)\z`, built on demand to recompute captures inside the longest span.
    end_anchored: Option<(Meta, Captures)>,
    hir: Hir,
}

/// One or more bytes of each set around a byte that is in neither. The separator decides where a
/// match can be, so a byte search finds it and both sides are plain runs.
struct Pair {
    left: ByteSet,
    byte: u8,
    right: ByteSet,
    /// The group number of each side, 0 for none.
    groups: [usize; 2],
}

enum Engine {
    Literal(memmem::Finder<'static>),
    /// One or more bytes of a set, as the given group.
    Run(ByteSet, usize),
    Pair(Pair),
    AnchorStart,
    AnchorEnd,
    Automaton(Box<Automaton>),
    Backtrack(Box<Program>),
}

/// The variant of a regex that searches whole blocks of lines. Its matches are exactly the
/// matches within each line.
enum Block {
    /// The pattern cannot be rewritten that way.
    Never,
    /// The regex itself already works.
    Same,
    /// Compiled when first needed.
    Pending(Node),
    Ready(Box<Regex>),
}

pub struct Regex {
    engine: Engine,
    pub groups: u32,
    /// With `-z` and `M`, each NUL-delimited segment is a line of its own.
    pub nul_multiline: bool,
    pub can_be_empty: bool,
    block: Block,
}

fn build_meta(hir: &Hir, captures: bool) -> Res<Meta> {
    let mut cfg = meta::Config::new()
        .utf8_empty(false)
        .nfa_size_limit(None)
        .hybrid_cache_capacity(8 << 20);
    if !captures {
        cfg = cfg.which_captures(thompson::WhichCaptures::Implicit);
    }
    Meta::builder()
        .configure(cfg)
        .build_from_hir(hir)
        .map_err(|_| SedError::usage(INVALID))
}

fn build_longest(hir: &Hir) -> Res<Longest> {
    let nfa = thompson::Compiler::new()
        .configure(
            thompson::Config::new()
                .utf8(false)
                .nfa_size_limit(None)
                .which_captures(thompson::WhichCaptures::None),
        )
        .build_from_hir(hir)
        .map_err(|_| SedError::usage(INVALID))?;
    let dfa = DFA::builder()
        .configure(
            DFA::config()
                .match_kind(MatchKind::All)
                .cache_capacity(8 << 20)
                .skip_cache_capacity_check(true),
        )
        .build_from_nfa(nfa)
        .map_err(|_| SedError::usage(INVALID))?;
    let cache = dfa.create_cache();
    Ok(Longest { dfa, cache })
}

impl Regex {
    pub fn new(raw: &[u8], dialect: Dialect, f: Flags) -> Res<Self> {
        let nul_multiline = f.multiline && f.null_data;
        let plain = |engine| Self {
            engine,
            groups: 0,
            nul_multiline,
            can_be_empty: true,
            block: Block::Never,
        };
        if !f.multiline && raw == b"^" {
            return Ok(plain(Engine::AnchorStart));
        }
        if !f.multiline && raw == b"$" {
            return Ok(plain(Engine::AnchorEnd));
        }
        let p = parse(raw, dialect, f)?;
        if p.backref {
            let prog =
                Program::new(&p.root, p.groups, f.icase).ok_or_else(|| SedError::usage(INVALID))?;
            return Ok(Self {
                groups: p.groups,
                ..plain(Engine::Backtrack(Box::new(prog)))
            });
        }
        let sep = if f.null_data { 0 } else { b'\n' };
        if !nul_multiline && let Some(lit) = literal_of(&p.root) {
            let block = if lit.contains(&sep) {
                Block::Never
            } else {
                Block::Same
            };
            return Ok(Self {
                can_be_empty: false,
                block,
                ..plain(Engine::Literal(memmem::Finder::new(&lit).into_owned()))
            });
        }
        if cost(&p.root) > 2_097_152 || depth(&p.root) > 31 {
            return bad(INVALID);
        }
        let mut re = Self::compile(&p.root, p.groups)?;
        re.nul_multiline = nul_multiline;
        re.block = match to_buffer(&p.root, sep) {
            Some(n) if !nul_multiline => Block::Pending(n),
            _ => Block::Never,
        };
        Ok(re)
    }

    fn compile(root: &Node, groups: u32) -> Res<Self> {
        let engine = match special(root) {
            Some(e) => e,
            None => {
                let hir = to_hir(root);
                let meta = build_meta(&hir, groups > 0)?;
                let longest = if greedy_is_longest(root) {
                    None
                } else {
                    Some(build_longest(&hir)?)
                };
                Engine::Automaton(Box::new(Automaton {
                    caps: meta.create_captures(),
                    meta,
                    longest,
                    end_anchored: None,
                    hir,
                }))
            }
        };
        Ok(Self {
            engine,
            groups,
            nul_multiline: false,
            can_be_empty: shape(root).1,
            block: Block::Never,
        })
    }

    pub fn has_block_form(&self) -> bool {
        !matches!(self.block, Block::Never)
    }

    /// The regex to use on whole blocks. Only call it when `has_block_form` holds.
    pub fn block_form(&mut self) -> Res<&mut Self> {
        if let Block::Pending(n) = &self.block {
            self.block = Block::Ready(Box::new(Self::compile(n, self.groups)?));
        }
        if let Block::Same = self.block {
            return Ok(self);
        }
        match &mut self.block {
            Block::Ready(r) => Ok(r),
            _ => unreachable!("the caller checked has_block_form"),
        }
    }

    pub fn is_anchor_start(&self) -> bool {
        matches!(self.engine, Engine::AnchorStart)
    }

    pub fn is_anchor_end(&self) -> bool {
        matches!(self.engine, Engine::AnchorEnd)
    }

    pub fn is_match(&mut self, hay: &[u8]) -> Res<bool> {
        if !self.nul_multiline {
            return self.is_match_segment(hay);
        }
        for seg in hay.split(|b| *b == 0) {
            if self.is_match_segment(seg)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_match_segment(&mut self, hay: &[u8]) -> Res<bool> {
        match &self.engine {
            Engine::AnchorStart | Engine::AnchorEnd => Ok(true),
            Engine::Automaton(a) => Ok(a.meta.is_match(hay)),
            _ => Ok(self.find_at(hay, 0)?.is_some()),
        }
    }

    /// The first match at or after `from`, extended to the longest.
    pub fn find_at(&mut self, hay: &[u8], from: usize) -> Res<Option<Span>> {
        if from > hay.len() {
            return Ok(None);
        }
        let at = |p| Some(Span { lo: p, hi: p });
        Ok(match &mut self.engine {
            Engine::Run(set, _) => run(set, hay, from),
            Engine::Pair(p) => p.find(hay, from).map(|(sp, _)| sp),
            Engine::Literal(f) => f.find(&hay[from..]).map(|p| Span {
                lo: from + p,
                hi: from + p + f.needle().len(),
            }),
            Engine::AnchorStart if from == 0 => at(0),
            Engine::AnchorStart => None,
            Engine::AnchorEnd => at(hay.len()),
            Engine::Automaton(a) => {
                let m = a.meta.search(&Input::new(hay).range(from..));
                m.map(|m| a.extend(hay, m.start(), m.end()))
            }
            Engine::Backtrack(p) => p.search(hay, from).map_err(limit)?.map(|c| c[0].unwrap()),
        })
    }

    /// The first match with its captures.
    pub fn captures_at(&mut self, hay: &[u8], from: usize) -> Res<Option<Caps>> {
        match &mut self.engine {
            Engine::Automaton(a) if from <= hay.len() => Ok(a.captures(hay, from)),
            Engine::Backtrack(p) => p.search(hay, from).map_err(limit),
            Engine::Run(set, group) => Ok(run(set, hay, from).map(|sp| {
                let mut c = Caps::default();
                c[*group] = Some(sp);
                c[0] = Some(sp);
                c
            })),
            Engine::Pair(p) => Ok(p.find(hay, from).map(|(sp, at)| {
                let mut c = Caps::default();
                c[p.groups[0]] = Some(Span { lo: sp.lo, hi: at });
                c[p.groups[1]] = Some(Span {
                    lo: at + 1,
                    hi: sp.hi,
                });
                c[0] = Some(sp);
                c
            })),
            _ => Ok(self.find_at(hay, from)?.map(|sp| {
                let mut c = Caps::default();
                c[0] = Some(sp);
                c
            })),
        }
    }
}

fn run(set: &ByteSet, hay: &[u8], from: usize) -> Option<Span> {
    let lo = from + hay.get(from..)?.iter().position(|b| set.has(*b))?;
    let len = hay[lo..].iter().position(|b| !set.has(*b));
    Some(Span {
        lo,
        hi: len.map_or(hay.len(), |n| lo + n),
    })
}

impl Pair {
    /// The next match and the position of its separator.
    fn find(&self, hay: &[u8], from: usize) -> Option<(Span, usize)> {
        for p in memchr::memchr_iter(self.byte, hay.get(from..)?) {
            let at = from + p;
            let left = hay[from..at].iter().rev();
            let left = left.take_while(|b| self.left.has(**b)).count();
            let right = hay[at + 1..].iter();
            let right = right.take_while(|b| self.right.has(**b)).count();
            if left > 0 && right > 0 {
                let (lo, hi) = (at - left, at + 1 + right);
                return Some((Span { lo, hi }, at));
            }
        }
        None
    }
}

/// `[set]+`, optionally in a group, as `(set, group)`.
fn repeated_set(n: &Node) -> Option<(ByteSet, usize)> {
    let (n, group) = match n {
        Node::Group(g, b) => (&**b, *g as usize),
        _ => (n, 0),
    };
    match n {
        Node::Repeat {
            min: 1,
            max: None,
            node,
        } => match **node {
            Node::Set(s) => Some((s, group)),
            _ => None,
        },
        _ => None,
    }
}

/// Common shapes that need no automaton. Captures are limited to the groups `s` can name.
fn special(root: &Node) -> Option<Engine> {
    if let Some((set, group)) = repeated_set(root) {
        return Some(Engine::Run(set, group));
    }
    let Node::Concat(v) = root else { return None };
    let [l, Node::Set(mid), r] = &v[..] else {
        return None;
    };
    let ((left, g1), (right, g2)) = (repeated_set(l)?, repeated_set(r)?);
    let byte = mid.single()?;
    (!left.has(byte) && !right.has(byte)).then_some(Engine::Pair(Pair {
        left,
        byte,
        right,
        groups: [g1, g2],
    }))
}

fn limit(_: Limit) -> SedError {
    SedError::usage("regex match step limit exceeded")
}

impl Automaton {
    fn extend(&mut self, hay: &[u8], lo: usize, hi: usize) -> Span {
        let hi = self.longest.as_mut().map_or(hi, |l| {
            let input = Input::new(hay).range(lo..).anchored(Anchored::Yes);
            // Cannot fail: word boundaries are ASCII (no quit bytes) and the cache never gives up.
            l.dfa
                .try_search_fwd(&mut l.cache, &input)
                .ok()
                .flatten()
                .map_or(hi, |m| m.offset().max(hi))
        });
        Span { lo, hi }
    }

    fn captures(&mut self, hay: &[u8], from: usize) -> Option<Caps> {
        self.meta
            .search_captures(&Input::new(hay).range(from..), &mut self.caps);
        let m = self.caps.get_match()?;
        let sp = self.extend(hay, m.start(), m.end());
        if sp.hi == m.end() {
            return Some(copy_caps(&self.caps));
        }
        if self.end_anchored.is_none() {
            let hir = Hir::concat(vec![self.hir.clone(), Hir::look(Look::End)]);
            let meta = build_meta(&hir, true).ok()?;
            let caps = meta.create_captures();
            self.end_anchored = Some((meta, caps));
        }
        let (meta, caps) = self.end_anchored.as_mut().unwrap();
        let input = Input::new(&hay[..sp.hi])
            .range(sp.lo..)
            .anchored(Anchored::Yes);
        meta.search_captures(&input, caps);
        let mut out = if caps.is_match() {
            copy_caps(caps)
        } else {
            Caps::default()
        };
        out[0] = Some(sp);
        Some(out)
    }
}

fn copy_caps(c: &Captures) -> Caps {
    let mut out = Caps::default();
    for (o, s) in out.iter_mut().zip(c.iter()) {
        *o = s.map(|s| Span {
            lo: s.start,
            hi: s.end,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(re: &str, hay: &str) -> Option<(usize, usize)> {
        let mut r = Regex::new(re.as_bytes(), Dialect::Ere, Flags::default())
            .unwrap_or_else(|e| panic!("{re}: {}", e.msg));
        r.find_at(hay.as_bytes(), 0).ok()?.map(|s| (s.lo, s.hi))
    }

    #[test]
    fn picks_the_longest_match() {
        assert_eq!(find("a|ab|abc", "xabcd"), Some((1, 4)));
        assert_eq!(find("(a?)(ab)?", "ab"), Some((0, 2)));
        assert_eq!(find("(a*)(ab)*", "aab"), Some((0, 3)));
        assert_eq!(find("a*ab?", "aab"), Some((0, 3)));
    }

    /// Wherever the shortcut applies, measuring with the DFA must give the same end.
    #[test]
    fn greedy_shortcut_agrees_with_the_longest_dfa() {
        let atoms = [
            "a", "b", "[ab]", "a*", "b+", "[ab]*", "a?", "(b?)", "a{1,2}", "\\b", "c*",
        ];
        let mut hays = vec![String::new()];
        for _ in 0..5 {
            let longer: Vec<String> = hays
                .iter()
                .flat_map(|h| ["a", "b", "c"].map(|c| format!("{h}{c}")))
                .collect();
            hays.extend(longer);
        }
        hays.sort();
        hays.dedup();
        for x in atoms {
            for y in atoms {
                for z in atoms {
                    let re = format!("{x}{y}{z}");
                    let p = parse(re.as_bytes(), Dialect::Ere, Flags::default()).unwrap();
                    if !greedy_is_longest(&p.root) {
                        continue;
                    }
                    let mut quick =
                        Regex::new(re.as_bytes(), Dialect::Ere, Flags::default()).unwrap();
                    let mut l = build_longest(&to_hir(&p.root)).unwrap();
                    for h in &hays {
                        let Some(sp) = quick.find_at(h.as_bytes(), 0).unwrap() else {
                            continue;
                        };
                        let input = Input::new(h).range(sp.lo..).anchored(Anchored::Yes);
                        let end = l.dfa.try_search_fwd(&mut l.cache, &input).unwrap().unwrap();
                        assert_eq!(sp.hi, end.offset(), "{re} on {h}");
                    }
                }
            }
        }
    }
}
