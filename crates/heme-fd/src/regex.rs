//! Blood's regex dialect: a parser that accepts and refuses exactly what `pkg/regex` does (with
//! the same byte ranges and wording), lowered onto `regex-automata` for matching.
//!
//! [`vm`] backs the two things that engine cannot express: possessive repeats and the
//! leftmost-longest spans `--color` highlights.
use regex_automata::meta;
use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, Look, Repetition};

const MAX_BYTES: usize = 4096;
const MAX_SETS: usize = 512;
const MAX_DEPTH: usize = 32;
const MAX_CAPTURES: usize = 64;
const MAX_UNROLL: u64 = 4096;
const MAX_NODES: u64 = 16_384;
/// Scalar classes one pattern may tell apart, counting end of input.
const MAX_CLASSES: usize = 64;
const INF: u32 = u32::MAX;

/// Why a pattern was refused, and the bytes that caused it.
#[derive(Debug, PartialEq)]
pub struct Refused {
    pub from: usize,
    pub to: usize,
    pub why: String,
}

type Res<T> = Result<T, Refused>;

fn refuse<T>(from: usize, to: usize, why: impl Into<String>) -> Res<T> {
    Err(Refused {
        from,
        to,
        why: why.into(),
    })
}

type Set = ClassUnicode;

fn range(lo: char, hi: char) -> Set {
    Set::new([ClassUnicodeRange::new(lo, hi)])
}

fn ranges(rs: &[(char, char)]) -> Set {
    Set::new(rs.iter().map(|r| ClassUnicodeRange::new(r.0, r.1)))
}

fn one(c: char) -> Set {
    range(c, c)
}

fn negated(mut s: Set) -> Set {
    s.negate();
    s
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Word {
    Boundary,
    NotBoundary,
    Start,
    End,
    StartHalf,
    EndHalf,
}

#[derive(Clone, Debug)]
enum Part {
    /// An empty alternative.
    Nothing,
    Sym(usize),
    TextStart,
    TextEnd,
    LineStart(bool),
    LineEnd(bool),
    Series(Vec<usize>),
    Choice(Vec<usize>),
    Repeat {
        body: usize,
        min: u32,
        max: u32,
        possessive: bool,
        lazy: bool,
    },
    Capture(usize),
    /// `(?!X)`, which this dialect parses and the search then refuses as fd does.
    Not,
    Word(Word, bool),
}

#[derive(Clone, Copy, Default)]
struct Flags {
    icase: bool,
    ascii: bool,
    dotall: bool,
    multiline: bool,
    crlf: bool,
    extended: bool,
    swap_greed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Plain,
    Not,
    Capture,
}

struct Frame {
    alts: Vec<Vec<usize>>,
    outer: Flags,
    open: usize,
    kind: Group,
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    flags: Flags,
    sets: Vec<Set>,
    parts: Vec<Part>,
    names: Vec<&'a str>,
    captures: usize,
}

/// One class item: its set, and the scalar when it spells exactly one.
struct ClassItem {
    set: Set,
    scalar: Option<char>,
}

impl ClassItem {
    fn scalar(c: char) -> Self {
        ClassItem {
            set: one(c),
            scalar: Some(c),
        }
    }
    fn class(set: Set) -> Self {
        ClassItem { set, scalar: None }
    }
}

#[derive(Clone, Copy)]
enum SetOp {
    None,
    And,
    Diff,
    Sym,
}

const RANGE_WHY: &str = "a class range needs one scalar on each side, in order";

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    fn next_char(&mut self) -> char {
        let c = self.text[self.at..].chars().next().expect("not at the end");
        self.at += c.len_utf8();
        c
    }

    fn part(&mut self, p: Part) -> usize {
        self.parts.push(p);
        self.parts.len() - 1
    }

    fn intern(&mut self, s: Set) -> Res<usize> {
        if let Some(i) = self.sets.iter().position(|x| *x == s) {
            return Ok(i);
        }
        if self.sets.len() >= MAX_SETS {
            let why = format!("a pattern may name at most {MAX_SETS} distinct atoms");
            return refuse(0, self.text.len(), why);
        }
        self.sets.push(s);
        Ok(self.sets.len() - 1)
    }

    fn symbol(&mut self, s: Set) -> Res<usize> {
        let id = self.intern(s)?;
        Ok(self.part(Part::Sym(id)))
    }

    /// Skips white space and comments, which only `x` ignores.
    fn gap(&mut self) {
        if !self.flags.extended {
            return;
        }
        while let Some(b) = self.peek() {
            if b == b'#' {
                while self.peek().is_some_and(|b| b != b'\n') {
                    self.at += 1;
                }
            } else if self.text[self.at..].starts_with(char::is_whitespace) {
                self.next_char();
            } else {
                break;
            }
        }
    }

    fn folded(&self, mut s: Set) -> Set {
        if !self.flags.icase {
            return s;
        }
        if self.flags.ascii {
            let mut low = s.clone();
            low.intersect(&range('A', 'Z'));
            let mut up = s.clone();
            up.intersect(&range('a', 'z'));
            let flip = |set: &Set| -> Vec<ClassUnicodeRange> {
                let f = |c: char| ((c as u8) ^ 32) as char;
                set.iter()
                    .map(|r| ClassUnicodeRange::new(f(r.start()), f(r.end())))
                    .collect()
            };
            let more = Set::new(flip(&low).into_iter().chain(flip(&up)));
            s.union(&more);
        } else {
            s.case_fold_simple();
        }
        s
    }

    fn frame(&self, open: usize, kind: Group) -> Frame {
        Frame {
            alts: vec![vec![]],
            outer: self.flags,
            open,
            kind,
        }
    }

    fn tree(&mut self) -> Res<usize> {
        let mut stack: Vec<Frame> = vec![];
        let mut cur = self.frame(0, Group::Plain);
        loop {
            self.gap();
            match self.peek() {
                None if stack.is_empty() => return Ok(self.close_alts(cur.alts)),
                None => return refuse(cur.open, self.at, "a group needs `)`"),
                Some(b'|') => {
                    self.at += 1;
                    cur.alts.push(vec![]);
                }
                Some(b'(') => {
                    if stack.len() + 1 >= MAX_DEPTH {
                        return refuse(self.at, self.at + 1, "groups nest too deep");
                    }
                    if let Some(next) = self.open_group()? {
                        stack.push(std::mem::replace(&mut cur, next));
                    }
                }
                Some(b')') => {
                    let Some(parent) = stack.pop() else {
                        return refuse(self.at, self.at + 1, "an unmatched `)`");
                    };
                    let done = std::mem::replace(&mut cur, parent);
                    let body = self.close_alts(done.alts);
                    self.at += 1;
                    self.flags = done.outer;
                    let part = match done.kind {
                        Group::Plain => body,
                        Group::Capture => self.part(Part::Capture(body)),
                        Group::Not if matches!(self.parts[body], Part::Sym(_)) => {
                            self.part(Part::Not)
                        }
                        Group::Not => {
                            let why = "an assertion may name one class or scalar, no more";
                            return refuse(done.open, self.at, why);
                        }
                    };
                    let part = self.quantified(part)?;
                    cur.alts.last_mut().unwrap().push(part);
                }
                Some(_) => {
                    let atom = self.atom()?;
                    let part = self.quantified(atom)?;
                    cur.alts.last_mut().unwrap().push(part);
                }
            }
        }
    }

    fn close_alts(&mut self, alts: Vec<Vec<usize>>) -> usize {
        let mut out = vec![];
        for mut kids in alts {
            out.push(match kids.len() {
                0 => self.part(Part::Nothing),
                1 => kids.pop().unwrap(),
                _ => self.part(Part::Series(kids)),
            });
        }
        if out.len() == 1 {
            out[0]
        } else {
            self.part(Part::Choice(out))
        }
    }

    /// Reads a group's opening; `None` for a bare flag group such as `(?i)`.
    fn open_group(&mut self) -> Res<Option<Frame>> {
        let open = self.at;
        self.at += 1;
        if self.peek() != Some(b'?') {
            self.capture(open, "")?;
            return Ok(Some(self.frame(open, Group::Capture)));
        }
        self.at += 1;
        match self.peek() {
            Some(b':') => {
                self.at += 1;
                Ok(Some(self.frame(open, Group::Plain)))
            }
            Some(b'i' | b'u' | b's' | b'm' | b'x' | b'U' | b'-' | b'R') => {
                let next = self.read_flags()?;
                let scoped = self.peek() == Some(b':');
                self.at += 1;
                let frame = scoped.then(|| self.frame(open, Group::Plain));
                self.flags = next;
                Ok(frame)
            }
            Some(b'=') => {
                let why = "`(?=...)` is refused; only `(?!X)` with one symbol";
                refuse(open, self.at + 1, why)
            }
            Some(b'!') => {
                self.at += 1;
                Ok(Some(self.frame(open, Group::Not)))
            }
            Some(b'<') => {
                self.at += 1;
                if matches!(self.peek(), Some(b'=' | b'!')) {
                    return refuse(open, self.at + 1, "lookbehind is refused");
                }
                self.named(open)
            }
            Some(b'P') => {
                self.at += 1;
                if self.peek() != Some(b'<') {
                    let why = "only `(?P<name>...)` is supported here";
                    return refuse(open, self.at + 1, why);
                }
                self.at += 1;
                self.named(open)
            }
            _ => refuse(open, self.at + 1, "an unknown group prefix is refused"),
        }
    }

    fn capture(&mut self, open: usize, name: &'a str) -> Res<()> {
        if self.captures >= MAX_CAPTURES {
            let why = format!("a pattern may name at most {MAX_CAPTURES} capture groups");
            return refuse(open, open + 1, why);
        }
        self.captures += 1;
        if !name.is_empty() {
            self.names.push(name);
        }
        Ok(())
    }

    fn named(&mut self, open: usize) -> Res<Option<Frame>> {
        let start = self.at;
        let Some(len) = memchr::memchr(b'>', &self.text.as_bytes()[start..]) else {
            return refuse(open, self.text.len(), "a capture group name needs `>`");
        };
        self.at += len;
        let name = &self.text[start..self.at];
        if name.is_empty() {
            return refuse(open, self.at + 1, "a capture group name may not be empty");
        }
        let valid = name.char_indices().all(|(i, c)| {
            c == '_' || c.is_alphabetic() || i > 0 && (c.is_numeric() || ".[]".contains(c))
        });
        if !valid {
            return refuse(start, self.at, "invalid capture group name");
        }
        if self.names.contains(&name) {
            return refuse(start, self.at, "duplicate capture group name");
        }
        self.at += 1;
        self.capture(open, name)?;
        Ok(Some(self.frame(open, Group::Capture)))
    }

    fn read_flags(&mut self) -> Res<Flags> {
        let mut f = self.flags;
        let (mut on, mut dangling, mut seen) = (true, false, vec![]);
        loop {
            let b = self.peek();
            let here = self.at;
            if let Some(c) = b
                && c != b'-'
                && b"iusmRxU".contains(&c)
            {
                if seen.contains(&c) {
                    return refuse(here, here + 1, "duplicate flag");
                }
                seen.push(c);
                dangling = false;
            }
            match b {
                Some(b'i') => f.icase = on,
                Some(b'u') => f.ascii = !on,
                Some(b's') => f.dotall = on,
                Some(b'm') => f.multiline = on,
                Some(b'R') => f.crlf = on,
                Some(b'x') => f.extended = on,
                Some(b'U') => f.swap_greed = on,
                Some(b'-') if !on => {
                    let why = "flag negation `-` may appear only once";
                    return refuse(here, here + 1, why);
                }
                Some(b'-') => (on, dangling) = (false, true),
                Some(b':' | b')') => {
                    if dangling {
                        return refuse(here - 1, here, "dangling flag negation `-`");
                    }
                    return Ok(f);
                }
                _ => {
                    let why = "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here";
                    return refuse(here, here + 1, why);
                }
            }
            self.at += 1;
        }
    }

    fn quantified(&mut self, atom: usize) -> Res<usize> {
        self.gap();
        let (min, max) = match self.peek() {
            Some(b'{') => self.bounds()?,
            Some(b @ (b'?' | b'*' | b'+')) => {
                self.at += 1;
                (u32::from(b == b'+'), if b == b'?' { 1 } else { INF })
            }
            _ => return Ok(atom),
        };
        self.gap();
        let next = self.peek();
        let possessive = next == Some(b'+');
        if possessive || next == Some(b'?') {
            self.at += 1;
        }
        if possessive && !matches!(self.parts[atom], Part::Sym(_)) {
            let why = "a possessive repeat needs one class or scalar, not a group";
            return refuse(self.at - 1, self.at, why);
        }
        let lazy = !possessive && (next == Some(b'?')) != self.flags.swap_greed;
        Ok(self.part(Part::Repeat {
            body: atom,
            min,
            max,
            possessive,
            lazy,
        }))
    }

    fn bound_gap(&mut self) {
        self.gap();
        while self.text[self.at..].starts_with(char::is_whitespace) {
            self.next_char();
        }
    }

    fn decimal(&mut self) -> Res<Option<u32>> {
        let from = self.at;
        let mut v = 0u64;
        while let Some(d @ b'0'..=b'9') = self.peek() {
            v = v * 10 + u64::from(d - b'0');
            if v > u64::from(u32::MAX) {
                return refuse(from, self.at + 1, "number too big in {} quantifier");
            }
            self.at += 1;
            self.gap();
        }
        Ok((self.at > from).then_some(v as u32))
    }

    /// `{m}`, `{m,}` or `{m,n}`, leaving the cursor past the closing brace.
    fn bounds(&mut self) -> Res<(u32, u32)> {
        let from = self.at;
        self.at += 1;
        self.bound_gap();
        let min = self.decimal()?;
        self.bound_gap();
        let need_number = "a repetition bound needs a number";
        let too_wide = format!("a repetition is unrolled and may span at most {MAX_UNROLL}");
        let (min, max) = match (self.peek(), min) {
            (Some(b'}' | b','), None) => return refuse(from, self.at + 1, need_number),
            (Some(b'}'), Some(m)) => {
                self.at += 1;
                (m, m)
            }
            (Some(b','), Some(m)) => {
                self.at += 1;
                self.gap();
                let mut max = INF;
                let mut open = true;
                if self.peek() != Some(b'}') {
                    self.bound_gap();
                    let Some(n) = self.decimal()? else {
                        return refuse(from, self.at, need_number);
                    };
                    (max, open) = (n, false);
                    self.bound_gap();
                }
                if self.peek() != Some(b'}') {
                    return refuse(from, self.at, "a repetition bound needs `}`");
                }
                self.at += 1;
                if max < m {
                    let why = "a repetition bound ends before it starts";
                    return refuse(from, self.at, why);
                }
                if !open && u64::from(max - m) > MAX_UNROLL {
                    return refuse(from, self.at, too_wide);
                }
                (m, max)
            }
            _ => return refuse(from, self.at, "a repetition bound needs `}`"),
        };
        if u64::from(min) > MAX_UNROLL {
            return refuse(from, self.at, too_wide);
        }
        Ok((min, max))
    }

    fn atom(&mut self) -> Res<usize> {
        let from = self.at;
        match self.peek().expect("not at the end") {
            b'[' => {
                let s = self.class(0)?;
                self.symbol(s)
            }
            b'.' => {
                self.at += 1;
                let s = match (self.flags.dotall, self.flags.crlf) {
                    (true, _) => range('\0', char::MAX),
                    (_, true) => negated(ranges(&[('\n', '\n'), ('\r', '\r')])),
                    _ => negated(one('\n')),
                };
                self.symbol(s)
            }
            b @ (b'^' | b'$') => {
                self.at += 1;
                let crlf = self.flags.crlf;
                let p = match (b, self.flags.multiline) {
                    (b'^', true) => Part::LineStart(crlf),
                    (b'^', false) => Part::TextStart,
                    (_, true) => Part::LineEnd(crlf),
                    (_, false) => Part::TextEnd,
                };
                Ok(self.part(p))
            }
            b'\\' => {
                let kind = match self.byte(from + 1) {
                    Some(b'A') => {
                        self.at += 2;
                        return Ok(self.part(Part::TextStart));
                    }
                    Some(b'z') => {
                        self.at += 2;
                        return Ok(self.part(Part::TextEnd));
                    }
                    Some(b'b') => Word::Boundary,
                    Some(b'B') => Word::NotBoundary,
                    Some(b'<') => Word::Start,
                    Some(b'>') => Word::End,
                    _ => {
                        let item = self.escape(true)?;
                        return self.symbol(item.set);
                    }
                };
                self.at += 2;
                let mut kind = kind;
                if kind == Word::Boundary {
                    for (name, k) in [
                        ("{start}", Word::Start),
                        ("{end}", Word::End),
                        ("{start-half}", Word::StartHalf),
                        ("{end-half}", Word::EndHalf),
                    ] {
                        if self.text[self.at..].starts_with(name) {
                            self.at += name.len();
                            kind = k;
                        }
                    }
                }
                let word = self.word();
                self.intern(word)?;
                Ok(self.part(Part::Word(kind, !self.flags.ascii)))
            }
            b'*' | b'+' | b'?' => {
                let why = "a repetition has nothing before it to repeat";
                refuse(from, from + 1, why)
            }
            b'{' => {
                let why = "a repetition bound has nothing before it to repeat";
                refuse(from, from + 1, why)
            }
            _ => {
                let c = self.next_char();
                let s = self.folded(one(c));
                self.symbol(s)
            }
        }
    }

    fn perl(&self, ascii: &[(char, char)], unicode: &str) -> Set {
        if self.flags.ascii {
            ranges(ascii)
        } else {
            property(unicode).expect("built-in class")
        }
    }

    fn word(&self) -> Set {
        self.perl(&[('0', '9'), ('A', 'Z'), ('_', '_'), ('a', 'z')], r"\w")
    }

    fn posix(&mut self) -> Res<Option<Set>> {
        let start = self.at;
        let rest = &self.text[start..];
        let Some(body) = rest.strip_prefix("[:") else {
            return Ok(None);
        };
        let Some(end) = body.find([':', ']', '[', '\n']) else {
            return Ok(None);
        };
        // A leading `^` is part of the token even though it is not part of the name.
        if !body[end..].starts_with(":]") {
            return Ok(None);
        }
        let (neg, name) = match body[..end].strip_prefix('^') {
            Some(n) => (true, n),
            None => (false, &body[..end]),
        };
        let to = start + 2 + end + 2;
        let set = match name {
            "digit" => ranges(&[('0', '9')]),
            "space" => ranges(&[('\t', '\r'), (' ', ' ')]),
            "word" => ranges(&[('0', '9'), ('A', 'Z'), ('_', '_'), ('a', 'z')]),
            "ascii" => range('\0', '\x7f'),
            "lower" => range('a', 'z'),
            "upper" => range('A', 'Z'),
            "graph" => range('!', '~'),
            "print" => range(' ', '~'),
            "alnum" => ranges(&[('0', '9'), ('A', 'Z'), ('a', 'z')]),
            "alpha" => ranges(&[('A', 'Z'), ('a', 'z')]),
            "blank" => ranges(&[('\t', '\t'), (' ', ' ')]),
            "cntrl" => ranges(&[('\0', '\x1f'), ('\x7f', '\x7f')]),
            "punct" => ranges(&[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')]),
            "xdigit" => ranges(&[('0', '9'), ('A', 'F'), ('a', 'f')]),
            _ => return refuse(start, to, "unknown POSIX character class"),
        };
        self.at = to;
        let mut set = self.folded(set);
        if neg {
            set.negate();
            if self.flags.ascii {
                set.intersect(&range('\0', '\x7f'));
            }
        }
        Ok(Some(set))
    }

    fn class(&mut self, depth: usize) -> Res<Set> {
        if depth >= MAX_DEPTH {
            return refuse(self.at, self.at + 1, "character classes nest too deep");
        }
        let open = self.at;
        self.at += 1;
        let neg = self.peek() == Some(b'^');
        if neg {
            self.at += 1;
        }
        let (mut acc, mut cur, mut op) = (Set::empty(), Set::empty(), SetOp::None);
        let mut first = true;
        while self.peek() == Some(b'-') {
            self.at += 1;
            cur.union(&one('-'));
            first = false;
        }
        let apply = |op, mut acc: Set, cur: &Set| {
            match op {
                SetOp::None => return cur.clone(),
                SetOp::And => acc.intersect(cur),
                SetOp::Diff => acc.difference(cur),
                SetOp::Sym => acc.symmetric_difference(cur),
            }
            acc
        };
        loop {
            let Some(b) = self.peek() else {
                return refuse(open, self.at, "an unclosed character class");
            };
            if b == b']' && !first {
                break;
            }
            if matches!(b, b'&' | b'-' | b'~') && self.byte(self.at + 1) == Some(b) {
                acc = apply(op, acc, &cur);
                cur = Set::empty();
                op = match b {
                    b'&' => SetOp::And,
                    b'-' => SetOp::Diff,
                    _ => SetOp::Sym,
                };
                self.at += 2;
                first = false;
                continue;
            }
            let item = self.class_item(depth)?;
            first = false;
            let dash = self.at;
            if (item.scalar.is_some() || b == b'\\')
                && self.peek() == Some(b'-')
                && self.byte(dash + 1).is_some_and(|n| n != b']' && n != b'-')
            {
                let Some(lo) = item.scalar else {
                    return refuse(dash, dash + 1, RANGE_WHY);
                };
                self.at += 1;
                let hi = self.class_item(depth)?;
                match hi.scalar {
                    Some(hi) if lo <= hi => cur.union(&self.folded(range(lo, hi))),
                    _ => return refuse(dash, self.at, RANGE_WHY),
                }
                continue;
            }
            cur.union(&if item.scalar.is_some() {
                self.folded(item.set)
            } else {
                item.set
            });
        }
        self.at += 1;
        let mut out = apply(op, acc, &cur);
        if neg {
            out.negate();
        }
        Ok(out)
    }

    fn class_item(&mut self, depth: usize) -> Res<ClassItem> {
        match self.peek() {
            Some(b'[') => {
                if let Some(set) = self.posix()? {
                    return Ok(ClassItem::class(set));
                }
                Ok(ClassItem::class(self.class(depth + 1)?))
            }
            Some(b'\\') => self.escape(false),
            _ => Ok(ClassItem::scalar(self.next_char())),
        }
    }

    fn escape(&mut self, fold: bool) -> Res<ClassItem> {
        let from = self.at;
        self.at += 1;
        let Some(b) = self.peek() else {
            return refuse(from, self.text.len(), "an unknown escape");
        };
        self.at += 1;
        let flip = |on: bool, s: Set| ClassItem::class(if on { negated(s) } else { s });
        let c = match b {
            b'p' | b'P' => return self.property(from, b == b'P'),
            b's' | b'S' => {
                let s = self.perl(&[('\t', '\r'), (' ', ' ')], r"\s");
                return Ok(flip(b == b'S', s));
            }
            b'd' | b'D' => return Ok(flip(b == b'D', self.perl(&[('0', '9')], r"\d"))),
            b'w' | b'W' => return Ok(flip(b == b'W', self.word())),
            b'b' | b'B' | b'A' | b'z' | b'Z' | b'y' | b'Y' | b'<' | b'>' => {
                let why = "this escape is refused; only classes, `$` and `(?!X)` are read";
                return refuse(from, self.at, why);
            }
            b'a' => '\x07',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'f' => '\x0c',
            b'v' => '\x0b',
            b'0' => '\0',
            b'x' | b'u' | b'U' => self.hex(b)?,
            _ if b.is_ascii() && !b.is_ascii_alphanumeric() => b as char,
            _ => return refuse(from, self.at, "an unknown escape"),
        };
        let mut item = ClassItem::scalar(c);
        if fold {
            item.set = self.folded(item.set);
        }
        Ok(item)
    }

    fn hex(&mut self, kind: u8) -> Res<char> {
        self.gap();
        let braced = self.peek() == Some(b'{');
        let width = match kind {
            b'x' => 2,
            b'u' => 4,
            _ => 8,
        };
        if braced {
            self.at += 1;
        }
        let start = self.at;
        let too_big = "hex escape names a scalar past U+10FFFF";
        let (mut n, mut value) = (0, 0u32);
        while braced || n < width {
            self.gap();
            let Some(d) = self.peek().and_then(|b| (b as char).to_digit(16)) else {
                break;
            };
            if value > 0x10_ffff / 16 {
                return refuse(start, self.at + 1, too_big);
            }
            value = value * 16 + d;
            n += 1;
            self.at += 1;
        }
        if braced {
            if n == 0 || self.peek() != Some(b'}') {
                let why = "braced hex escape needs one or more hexadecimal digits";
                return refuse(start, self.at + 1, why);
            }
            self.at += 1;
        } else if n != width {
            let why = format!("hex escape needs {width} hexadecimal digits");
            return refuse(start, self.at + 1, why);
        }
        if value > 0x10_ffff {
            return refuse(start, self.at, too_big);
        }
        char::from_u32(value).map_or_else(
            || refuse(start, self.at, "hex escape names a UTF-16 surrogate"),
            Ok,
        )
    }

    fn property_name(&mut self, from: usize) -> Res<String> {
        self.gap();
        match self.peek() {
            Some(b) if b.is_ascii_alphabetic() => {
                self.at += 1;
                return Ok((b as char).to_string());
            }
            Some(b'{') => self.at += 1,
            _ => {
                let why = "a property is a single letter or `{name}`";
                return refuse(from, self.at, why);
            }
        }
        let mut name = String::new();
        loop {
            self.gap();
            match self.peek() {
                None => return refuse(from, self.at, "a property needs `}`"),
                Some(b'}') => {
                    self.at += 1;
                    return Ok(name);
                }
                Some(_) => name.push(self.next_char()),
            }
        }
    }

    fn property(&mut self, from: usize, neg: bool) -> Res<ClassItem> {
        let raw = self.property_name(from)?;
        let (inner, name) = match raw.strip_prefix('^') {
            Some(n) => (true, n),
            None => (false, &raw[..]),
        };
        let unequal = name.contains("!=");
        let name = name.replacen("!=", "=", 1);
        if self.flags.ascii {
            let why = "Unicode property escape is not allowed under `(?-u)`";
            return refuse(from, self.at, why);
        }
        // `L&` is Unicode's own alias for cased letters. The segmentation properties the engine
        // knows are not part of this dialect.
        let name = if name == "L&" { "LC".into() } else { name };
        let norm = |s: &str| {
            let keep = |c: &char| c.is_ascii_alphanumeric();
            s.chars()
                .filter(keep)
                .collect::<String>()
                .to_ascii_lowercase()
        };
        let breaks = name.split_once('=').is_some_and(|(key, value)| {
            match &norm(key)[..] {
                "gcb" | "graphemeclusterbreak" | "wb" | "wordbreak" => true,
                "sb" | "sentencebreak" => true,
                // These are not general categories, though the engine takes them for one.
                "gc" | "generalcategory" => {
                    matches!(&norm(value)[..], "any" | "ascii" | "assigned")
                }
                _ => false,
            }
        });
        let plain = !breaks && !name.is_empty() && !name.contains(['^', '{', '}', '\\', '!']);
        let set = plain.then(|| property(&format!("\\p{{{name}}}"))).flatten();
        let Some(set) = set.filter(|s| s.iter().next().is_some()) else {
            let why = "no Unicode property or script is called that";
            return refuse(from, self.at, why);
        };
        let mut set = self.folded(set);
        if (neg != inner) != unequal {
            set.negate();
        }
        Ok(ClassItem::class(set))
    }
}

/// The set a single class escape names in the pinned Unicode tables.
fn property(escape: &str) -> Option<Set> {
    match regex_syntax::parse(escape).ok()?.into_kind() {
        regex_syntax::hir::HirKind::Class(Class::Unicode(c)) => Some(c),
        regex_syntax::hir::HirKind::Literal(l) => {
            std::str::from_utf8(&l.0).ok()?.chars().next().map(one)
        }
        _ => None,
    }
}

/// How many nodes the unrolled automaton needs.
fn cost(parts: &[Part], id: usize) -> u64 {
    let sum = |kids: &[usize]| {
        kids.iter()
            .fold(0u64, |t, k| t.saturating_add(cost(parts, *k)))
    };
    match &parts[id] {
        Part::Nothing => 0,
        Part::Capture(b) => cost(parts, *b).saturating_add(2),
        Part::Series(k) => sum(k),
        Part::Choice(k) => sum(k).saturating_add(k.len() as u64 - 1),
        Part::Repeat {
            body,
            min,
            max,
            possessive,
            ..
        } => {
            if *max == 0 {
                return 0;
            }
            let step = cost(parts, *body).max(1);
            let (min, extra) = (u64::from(*min), u64::from(*possessive));
            if *max == INF {
                (min + 1).saturating_mul(step).saturating_add(1 + extra)
            } else {
                let opt = (u64::from(*max) - min).saturating_mul(step.saturating_add(1));
                min.saturating_mul(step)
                    .saturating_add(opt)
                    .saturating_add(extra)
            }
        }
        _ => 1,
    }
}

/// Whether the sets split the scalars into more classes than one DFA mask holds.
fn too_many_classes(sets: &[Set]) -> bool {
    if sets.len() < 6 {
        return false;
    }
    let mut edges: Vec<(u32, usize)> = vec![];
    for (i, s) in sets.iter().enumerate() {
        for r in s.iter() {
            edges.push((r.start() as u32, i));
            edges.push((r.end() as u32 + 1, i));
        }
    }
    edges.sort_unstable();
    let mut sig = vec![0u64; sets.len().div_ceil(64)];
    let mut seen = std::collections::HashSet::new();
    let mut at = 0u32;
    for (pos, i) in edges {
        // Surrogates never stand alone: no text spells them.
        if pos > at && (at, pos) != (0xd800, 0xe000) {
            seen.insert(sig.clone());
            if seen.len() + 1 > MAX_CLASSES {
                return true;
            }
        }
        sig[i / 64] ^= 1 << (i % 64);
        at = pos;
    }
    if at <= 0x10_ffff {
        seen.insert(sig);
    }
    seen.len() + 1 > MAX_CLASSES
}

/// Which starts a part can match from: always the text start, sometimes, or never pinned to it.
#[derive(Clone, Copy, PartialEq)]
enum Front {
    All,
    Some,
    None,
}

fn zero_width(parts: &[Part], id: usize) -> bool {
    match &parts[id] {
        Part::Sym(_) => false,
        Part::Series(k) | Part::Choice(k) => k.iter().all(|k| zero_width(parts, *k)),
        Part::Capture(b) => zero_width(parts, *b),
        Part::Repeat { body, max, .. } => *max == 0 || zero_width(parts, *body),
        _ => true,
    }
}

fn starting(parts: &[Part], id: usize) -> Front {
    match &parts[id] {
        Part::TextStart => Front::All,
        Part::Capture(b) => starting(parts, *b),
        Part::Series(kids) => {
            let mut some = Front::None;
            for k in kids {
                match starting(parts, *k) {
                    Front::All => return Front::All,
                    Front::Some => some = Front::Some,
                    Front::None => {}
                }
                if !zero_width(parts, *k) {
                    break;
                }
            }
            some
        }
        Part::Choice(kids) => {
            let fronts: Vec<Front> = kids.iter().map(|k| starting(parts, *k)).collect();
            if fronts.iter().all(|f| *f == Front::All) {
                Front::All
            } else if fronts.iter().any(|f| *f != Front::None) {
                Front::Some
            } else {
                Front::None
            }
        }
        Part::Repeat { body, min, max, .. } if *max > 0 => match starting(parts, *body) {
            Front::All if *min == 0 => Front::Some,
            f => f,
        },
        _ => Front::None,
    }
}

/// Whether every `^` below `id` stands where the text start still can be.
fn anchors_lead(parts: &[Part], id: usize, front: bool) -> bool {
    match &parts[id] {
        Part::TextStart => front,
        Part::Series(kids) => {
            let mut at = front;
            kids.iter().all(|k| {
                let ok = anchors_lead(parts, *k, at);
                at &= zero_width(parts, *k);
                ok
            })
        }
        Part::Choice(kids) => kids.iter().all(|k| anchors_lead(parts, *k, front)),
        Part::Capture(b) => anchors_lead(parts, *b, front),
        Part::Repeat { body, max, .. } => {
            *max == 0 || anchors_lead(parts, *body, front && zero_width(parts, *body))
        }
        _ => true,
    }
}

/// Whether the search reports the first alternative that matches rather than the longest one.
fn prefers_first(parts: &[Part], root: usize) -> bool {
    let special = parts.iter().any(|p| {
        matches!(
            p,
            Part::LineStart(_) | Part::LineEnd(_) | Part::Repeat { lazy: true, .. }
        )
    });
    let mut bare = root;
    while let Part::Capture(b) = parts[bare] {
        bare = b;
    }
    let literal = |k: &usize| match &parts[*k] {
        Part::Series(s) => s.iter().all(|x| matches!(parts[*x], Part::Sym(_))),
        p => matches!(p, Part::Sym(_)),
    };
    let wide = matches!(&parts[bare], Part::Choice(k) if k.len() > 64 && k.iter().all(literal));
    special || wide || starting(parts, root) == Front::Some || !anchors_lead(parts, root, true)
}

fn lower(parts: &[Part], sets: &[Set], id: usize) -> Hir {
    let all = |kids: &[usize]| kids.iter().map(|k| lower(parts, sets, *k)).collect();
    match &parts[id] {
        Part::Nothing => Hir::empty(),
        Part::Sym(s) => Hir::class(Class::Unicode(sets[*s].clone())),
        Part::TextStart => Hir::look(Look::Start),
        Part::TextEnd => Hir::look(Look::End),
        Part::LineStart(crlf) => Hir::look(if *crlf {
            Look::StartCRLF
        } else {
            Look::StartLF
        }),
        Part::LineEnd(crlf) => Hir::look(if *crlf { Look::EndCRLF } else { Look::EndLF }),
        Part::Series(k) => Hir::concat(all(k)),
        Part::Choice(k) => Hir::alternation(all(k)),
        Part::Capture(b) => lower(parts, sets, *b),
        Part::Repeat {
            body,
            min,
            max,
            lazy,
            ..
        } => Hir::repetition(Repetition {
            min: *min,
            max: (*max != INF).then_some(*max),
            greedy: !lazy,
            sub: Box::new(lower(parts, sets, *body)),
        }),
        Part::Not => Hir::fail(),
        Part::Word(w, unicode) => Hir::look(match (w, unicode) {
            (Word::Boundary, true) => Look::WordUnicode,
            (Word::Boundary, false) => Look::WordAscii,
            (Word::NotBoundary, true) => Look::WordUnicodeNegate,
            (Word::NotBoundary, false) => Look::WordAsciiNegate,
            (Word::Start, true) => Look::WordStartUnicode,
            (Word::Start, false) => Look::WordStartAscii,
            (Word::End, true) => Look::WordEndUnicode,
            (Word::End, false) => Look::WordEndAscii,
            (Word::StartHalf, true) => Look::WordStartHalfUnicode,
            (Word::StartHalf, false) => Look::WordStartHalfAscii,
            (Word::EndHalf, true) => Look::WordEndHalfUnicode,
            (Word::EndHalf, false) => Look::WordEndHalfAscii,
        }),
    }
}

/// A compiled pattern.
pub struct Regex {
    /// Absent for a possessive repeat, which only the VM can run.
    fast: Option<meta::Regex>,
    vm: vm::Program,
}

impl Regex {
    pub fn new(text: &str, icase: bool) -> Res<Regex> {
        let body = if icase {
            format!("(?i){text}")
        } else {
            text.into()
        };
        let shift = if icase { 4 } else { 0 };
        Self::compile(&body, text.len()).map_err(|r| {
            // Report whole characters of the pattern as the user wrote it.
            let floor = |mut i: usize| {
                i = i.min(body.len());
                while !body.is_char_boundary(i) {
                    i -= 1;
                }
                i
            };
            let from = floor(r.from);
            let mut to = r.to.clamp(from, body.len().max(from));
            while !body.is_char_boundary(to) {
                to += 1;
            }
            Refused {
                from: from.saturating_sub(shift),
                to: to.saturating_sub(shift),
                why: r.why,
            }
        })
    }

    fn compile(body: &str, len: usize) -> Res<Regex> {
        if body.len() > MAX_BYTES {
            let why = format!("a pattern may be at most {MAX_BYTES} bytes");
            return refuse(MAX_BYTES, body.len(), why);
        }
        let mut p = Parser {
            text: body,
            at: 0,
            flags: Flags::default(),
            sets: vec![],
            parts: vec![],
            names: vec![],
            captures: 0,
        };
        let root = p.tree()?;
        let (parts, sets) = (p.parts, p.sets);
        if cost(&parts, root) > MAX_NODES {
            let why = format!("the pattern exceeds the {MAX_NODES} node budget");
            return refuse(0, body.len(), why);
        }
        if parts.iter().any(|p| matches!(p, Part::Not)) {
            let why =
                "lookaround is not supported, as fd refuses it too (use -g or -F for a literal)";
            // This one is worded against the pattern as written.
            return refuse(body.len() - len, body.len(), why);
        }
        let mode = |u: bool| {
            parts
                .iter()
                .any(|p| matches!(p, Part::Word(_, x) if *x == u))
        };
        if mode(true) && mode(false) {
            let why = "mixing Unicode and ASCII word boundaries in one pattern is refused";
            return refuse(0, body.len(), why);
        }
        if too_many_classes(&sets) {
            let why = "the pattern names more classes than one mask holds";
            return refuse(0, body.len(), why);
        }
        let possessive = parts.iter().any(|p| {
            matches!(
                p,
                Part::Repeat {
                    possessive: true,
                    ..
                }
            )
        });
        let fast = if possessive {
            None
        } else {
            let config = meta::Config::new()
                .utf8_empty(false)
                .nfa_size_limit(None)
                .which_captures(regex_automata::nfa::thompson::WhichCaptures::Implicit);
            meta::Builder::new()
                .configure(config)
                .build_from_hir(&lower(&parts, &sets, root))
                .ok()
        };
        let longest = !prefers_first(&parts, root);
        let vm = vm::Program::new(&parts, sets, root, longest);
        Ok(Regex { fast, vm })
    }

    pub fn is_match(&self, text: &[u8]) -> bool {
        match &self.fast {
            Some(r) => r.is_match(text),
            None => self.vm.find(text).is_some(),
        }
    }

    pub fn find(&self, text: &[u8]) -> Option<(usize, usize)> {
        if self.fast.as_ref().is_some_and(|r| !r.is_match(text)) {
            return None;
        }
        self.vm.find(text)
    }
}

/// A small thread-list matcher over scalar sets.
mod vm {
    use super::{INF, Part, Set, Word};

    enum Op {
        Set(usize),
        /// Tries the first target before the second.
        Split(usize, usize),
        Jump(usize),
        TextStart,
        TextEnd,
        LineStart(bool),
        LineEnd(bool),
        Word(Word, bool),
        /// The next scalar, if any, is outside the set.
        NotNext(usize),
        Match,
    }

    pub struct Program {
        ops: Vec<Op>,
        sets: Vec<Set>,
        longest: bool,
    }

    /// The scalar at `at` and its width; `None` in the middle for a byte that starts none.
    fn decode(t: &[u8], at: usize) -> Option<(char, usize)> {
        let rest = &t[at..t.len().min(at + 4)];
        let s = match std::str::from_utf8(rest) {
            Ok(s) => s,
            Err(e) => std::str::from_utf8(&rest[..e.valid_up_to()]).ok()?,
        };
        s.chars().next().map(|c| (c, c.len_utf8()))
    }

    fn decode_before(t: &[u8], at: usize) -> Option<char> {
        (1..=4.min(at)).find_map(|n| decode(t, at - n).filter(|(_, w)| *w == n).map(|(c, _)| c))
    }

    fn holds(s: &Set, c: char) -> bool {
        s.ranges()
            .binary_search_by(|r| {
                if c < r.start() {
                    std::cmp::Ordering::Greater
                } else if c > r.end() {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }

    fn is_word(c: char, unicode: bool) -> bool {
        if unicode {
            regex_syntax::try_is_word_character(c).unwrap_or(false)
        } else {
            c.is_ascii_alphanumeric() || c == '_'
        }
    }

    impl Program {
        pub fn new(parts: &[Part], sets: Vec<Set>, root: usize, longest: bool) -> Self {
            let mut p = Program {
                ops: vec![],
                sets,
                longest,
            };
            p.emit(parts, root);
            p.ops.push(Op::Match);
            p
        }

        fn split(&mut self, body: usize, lazy: bool) -> usize {
            let at = self.ops.len();
            self.ops.push(if lazy {
                Op::Split(usize::MAX, body)
            } else {
                Op::Split(body, usize::MAX)
            });
            at
        }

        /// Points a split's open exit here.
        fn land(&mut self, at: usize) {
            let here = self.ops.len();
            match &mut self.ops[at] {
                Op::Split(a, _) if *a == usize::MAX => *a = here,
                Op::Split(_, b) | Op::Jump(b) => *b = here,
                _ => unreachable!("only splits and jumps are patched"),
            }
        }

        fn emit(&mut self, parts: &[Part], id: usize) {
            match &parts[id] {
                Part::Nothing | Part::Not => {}
                Part::Sym(s) => self.ops.push(Op::Set(*s)),
                Part::TextStart => self.ops.push(Op::TextStart),
                Part::TextEnd => self.ops.push(Op::TextEnd),
                Part::LineStart(c) => self.ops.push(Op::LineStart(*c)),
                Part::LineEnd(c) => self.ops.push(Op::LineEnd(*c)),
                Part::Word(w, u) => self.ops.push(Op::Word(*w, *u)),
                Part::Capture(b) => self.emit(parts, *b),
                Part::Series(k) => k.iter().for_each(|k| self.emit(parts, *k)),
                Part::Choice(kids) => {
                    let mut ends = vec![];
                    for (i, k) in kids.iter().enumerate() {
                        if i + 1 == kids.len() {
                            self.emit(parts, *k);
                            break;
                        }
                        let split = self.split(self.ops.len() + 1, false);
                        self.emit(parts, *k);
                        ends.push(self.ops.len());
                        self.ops.push(Op::Jump(usize::MAX));
                        self.land(split);
                    }
                    ends.into_iter().for_each(|e| self.land(e));
                }
                Part::Repeat {
                    body,
                    min,
                    max,
                    possessive,
                    lazy,
                } => {
                    for _ in 0..*min {
                        self.emit(parts, *body);
                    }
                    let mut exits = vec![];
                    if *max == INF {
                        let top = self.ops.len();
                        exits.push(self.split(top + 1, *lazy));
                        self.emit(parts, *body);
                        self.ops.push(Op::Jump(top));
                    } else {
                        for _ in *min..*max {
                            exits.push(self.split(self.ops.len() + 1, *lazy));
                            self.emit(parts, *body);
                        }
                    }
                    if !possessive {
                        exits.into_iter().for_each(|e| self.land(e));
                        return;
                    }
                    // Only a run that stopped short has to prove the next scalar ends it.
                    let full = self.ops.len();
                    self.ops.push(Op::Jump(usize::MAX));
                    exits.into_iter().for_each(|e| self.land(e));
                    if let Part::Sym(s) = &parts[*body] {
                        self.ops.push(Op::NotNext(*s));
                    }
                    self.land(full);
                }
            }
        }

        fn passes(&self, op: &Op, t: &[u8], at: usize) -> bool {
            let (prev, next) = (at.checked_sub(1).map(|i| t[i]), t.get(at).copied());
            match op {
                Op::TextStart => at == 0,
                Op::TextEnd => at == t.len(),
                Op::LineStart(false) => prev.is_none_or(|b| b == b'\n'),
                Op::LineEnd(false) => next.is_none_or(|b| b == b'\n'),
                Op::LineStart(true) => {
                    prev.is_none_or(|b| b == b'\n' || b == b'\r' && next != Some(b'\n'))
                }
                Op::LineEnd(true) => {
                    next.is_none_or(|b| b == b'\r' || b == b'\n' && prev != Some(b'\r'))
                }
                Op::NotNext(s) => {
                    at == t.len() || decode(t, at).is_some_and(|(c, _)| !holds(&self.sets[*s], c))
                }
                Op::Word(w, uni) => {
                    let a = decode_before(t, at);
                    let b = if at < t.len() { decode(t, at) } else { None }.map(|x| x.0);
                    let broken = *uni && (at > 0 && a.is_none() || at < t.len() && b.is_none());
                    let (a, b) = (
                        a.is_some_and(|c| is_word(c, *uni)),
                        b.is_some_and(|c| is_word(c, *uni)),
                    );
                    match w {
                        Word::Boundary => a != b,
                        Word::NotBoundary => a == b && !broken,
                        Word::Start => !a && b,
                        Word::End => a && !b,
                        Word::StartHalf => !a,
                        Word::EndHalf => !b,
                    }
                }
                _ => true,
            }
        }

        /// Adds `pc` and everything reachable without consuming, in priority order.
        fn follow(&self, pc: usize, t: &[u8], at: usize, seen: &mut [bool], list: &mut Vec<usize>) {
            let mut stack = vec![pc];
            while let Some(pc) = stack.pop() {
                if std::mem::replace(&mut seen[pc], true) {
                    continue;
                }
                match &self.ops[pc] {
                    Op::Split(a, b) => stack.extend([*b, *a]),
                    Op::Jump(a) => stack.push(*a),
                    Op::Set(_) | Op::Match => list.push(pc),
                    op if self.passes(op, t, at) => stack.push(pc + 1),
                    _ => {}
                }
            }
        }

        fn run(&self, t: &[u8], start: usize) -> Option<usize> {
            let mut seen = vec![false; self.ops.len()];
            let mut list = vec![];
            self.follow(0, t, start, &mut seen, &mut list);
            let (mut at, mut end) = (start, None);
            while !list.is_empty() {
                let next = if at < t.len() { decode(t, at) } else { None };
                let mut after = vec![];
                seen.fill(false);
                for pc in list {
                    match &self.ops[pc] {
                        Op::Match => {
                            end = Some(at);
                            if !self.longest {
                                break;
                            }
                        }
                        Op::Set(s) => {
                            if let Some((c, w)) = next
                                && holds(&self.sets[*s], c)
                            {
                                self.follow(pc + 1, t, at + w, &mut seen, &mut after);
                            }
                        }
                        _ => {}
                    }
                }
                list = after;
                at += next.map_or(1, |n| n.1);
            }
            end
        }

        pub fn find(&self, t: &[u8]) -> Option<(usize, usize)> {
            let mut at = 0;
            while at <= t.len() {
                if let Some(end) = self.run(t, at) {
                    return Some((at, end));
                }
                at += if at < t.len() {
                    decode(t, at).map_or(1, |d| d.1)
                } else {
                    1
                };
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(p: &str) -> (usize, usize, String) {
        let r = Regex::new(p, false).err().expect("refused");
        (r.from, r.to, r.why)
    }

    #[test]
    fn refusals_name_the_offending_bytes() {
        assert_eq!(why("a(").0, 1);
        assert_eq!(why("[b-a]").2, RANGE_WHY);
        assert_eq!(why("a{5000}").0, 1);
        let folded = Regex::new("x(", true).err().unwrap();
        assert_eq!((folded.from, folded.to), (1, 2));
    }

    #[test]
    fn possessive_repeats_give_nothing_back() {
        let r = Regex::new("^a++b", false).unwrap();
        assert!(r.is_match(b"aab"));
        assert!(!Regex::new("a++a", false).unwrap().is_match(b"aaa"));
        assert!(Regex::new("^a{1,2}+a", false).unwrap().is_match(b"aaa"));
    }

    #[test]
    fn spans_prefer_the_longest_alternative() {
        let r = Regex::new("a|ab", false).unwrap();
        assert_eq!(r.find(b"xab"), Some((1, 3)));
        let r = Regex::new("a|ab??", false).unwrap();
        assert_eq!(r.find(b"xab"), Some((1, 2)));
    }

    #[test]
    fn vm_and_engine_agree_on_random_patterns() {
        let atoms = [
            "a", "b", "é", ".", "[ab]", "[^a]", r"\w", r"\b", r"\B", "^", "$", "(", ")", "|", "*",
            "+?", "?", "{1,2}",
        ];
        let texts = ["", "a", "ab", "éa b", "aabb", "b.a"];
        let mut seed = 7u64;
        let mut step = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut compiled = 0;
        for _ in 0..3_000 {
            let p: String = (0..1 + step(6)).map(|_| atoms[step(atoms.len())]).collect();
            let Ok(r) = Regex::new(&p, false) else {
                continue;
            };
            compiled += 1;
            for t in texts {
                let fast = r.fast.as_ref().map(|f| f.is_match(t));
                assert_eq!(
                    fast,
                    Some(r.vm.find(t.as_bytes()).is_some()),
                    "{p:?} on {t:?}"
                );
            }
        }
        assert!(compiled > 200);
    }
}
