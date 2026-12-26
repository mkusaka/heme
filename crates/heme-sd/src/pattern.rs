//! Parser for Blood's default regex dialect.
//!
//! It is close to Rust's `regex` syntax, but not equal: it also reads `(?!X)` for one class or
//! scalar and possessive repeats of one symbol, and it refuses some patterns Rust accepts. The
//! refusals name byte ranges the user sees, so the parser follows Blood's step by step.
use regex_syntax::hir::{
    Capture, Class, ClassUnicode, ClassUnicodeRange, Hir, HirKind, Look, Repetition,
};
use std::collections::HashSet;

/// Why a pattern was refused, and the bytes that caused it.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub from: usize,
    pub to: usize,
    pub why: String,
}

type Res<T> = Result<T, Refused>;

fn refuse<T>(from: usize, to: usize, why: impl Into<String>) -> Res<T> {
    let why = why.into();
    Err(Refused { from, to, why })
}

#[derive(Clone, Debug)]
pub enum Part {
    Nothing,
    Symbol(ClassUnicode),
    Look(Look),
    Series(Vec<Part>),
    Choice(Vec<Part>),
    Repeat {
        body: Box<Part>,
        min: u32,
        max: Option<u32>,
        lazy: bool,
        possessive: bool,
    },
    Capture {
        index: usize,
        body: Box<Part>,
    },
    /// `(?!X)`. In Unicode mode it also refuses an ill-formed byte at that position.
    Not {
        set: ClassUnicode,
        strict: bool,
    },
}

#[derive(Debug)]
pub struct Pattern {
    pub root: Part,
    pub names: Vec<Option<String>>,
    pub has_choice: bool,
    pub has_lazy: bool,
    pub has_multiline: bool,
    /// `(?!X)` or a possessive repeat, which `regex-automata` cannot express.
    pub has_lookahead: bool,
    pub mixed_anchor: bool,
}

const MAX_BYTES: usize = 4096;
const MAX_ATOMS: usize = 512;
const MAX_NODES: u64 = 16384;
const MAX_CAPTURES: usize = 64;
const MAX_DEPTH: usize = 32;
const MAX_REPEAT: u32 = 4096;
/// Distinct symbol classes, end of input included, that one Blood mask can hold.
const MAX_CLASSES: usize = 64;

#[derive(Clone, Copy)]
struct Flags {
    icase: bool,
    unicode: bool,
    dotall: bool,
    multiline: bool,
    crlf: bool,
    extended: bool,
    swap_greed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Not,
    Capture(usize),
}

struct Frame {
    alts: Vec<Vec<Part>>,
    outer: Flags,
    open: usize,
    kind: Kind,
    /// Whether the latest single symbol was read in Unicode mode.
    symbol_unicode: bool,
}

impl Frame {
    fn new(open: usize, outer: Flags, kind: Kind) -> Self {
        Self {
            alts: vec![vec![]],
            outer,
            open,
            kind,
            symbol_unicode: false,
        }
    }
    fn push(&mut self, p: Part) {
        self.alts.last_mut().unwrap().push(p);
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    flags: Flags,
    sets: HashSet<Vec<(char, char)>>,
    names: Vec<Option<String>>,
    has_choice: bool,
    has_lazy: bool,
    has_multiline: bool,
    has_lookahead: bool,
    /// Which kinds of word boundary were used: ASCII, Unicode.
    boundaries: [bool; 2],
}

/// One item of a class, and whether it may start or end a range.
struct Item {
    set: ClassUnicode,
    scalar: Option<char>,
}

fn class(ranges: &[(char, char)]) -> ClassUnicode {
    ClassUnicode::new(
        ranges
            .iter()
            .map(|&(lo, hi)| ClassUnicodeRange::new(lo, hi)),
    )
}

fn key(set: &ClassUnicode) -> Vec<(char, char)> {
    set.iter().map(|r| (r.start(), r.end())).collect()
}

fn negated(mut set: ClassUnicode) -> ClassUnicode {
    set.negate();
    set
}

/// A named Unicode class such as `\w` or `\p{Greek}`, resolved by `regex-syntax`.
fn unicode_class(pattern: &str) -> Option<ClassUnicode> {
    match regex_syntax::parse(pattern).ok()?.into_kind() {
        HirKind::Class(Class::Unicode(c)) => Some(c),
        // A property with one member comes back as a literal.
        HirKind::Literal(l) => {
            let c = std::str::from_utf8(&l.0).ok()?.chars().next()?;
            Some(class(&[(c, c)]))
        }
        _ => None,
    }
}

const ASCII_WORD: &[(char, char)] = &[('0', '9'), ('A', 'Z'), ('_', '_'), ('a', 'z')];

fn posix(name: &str) -> Option<&'static [(char, char)]> {
    Some(match name {
        "digit" => &[('0', '9')],
        "space" => &[('\t', '\r'), (' ', ' ')],
        "word" => ASCII_WORD,
        "ascii" => &[('\0', '\x7f')],
        "lower" => &[('a', 'z')],
        "upper" => &[('A', 'Z')],
        "graph" => &[('!', '~')],
        "print" => &[(' ', '~')],
        "alnum" => &[('0', '9'), ('A', 'Z'), ('a', 'z')],
        "alpha" => &[('A', 'Z'), ('a', 'z')],
        "blank" => &[('\t', '\t'), (' ', ' ')],
        "cntrl" => &[('\0', '\x1f'), ('\x7f', '\x7f')],
        "punct" => &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')],
        "xdigit" => &[('0', '9'), ('A', 'F'), ('a', 'f')],
        _ => return None,
    })
}

const RANGE: &str = "a class range needs one scalar on each side, in order";
const NEEDS_NUMBER: &str = "a repetition bound needs a number";
const NEEDS_BRACE: &str = "a repetition bound needs `}`";
const NO_PROPERTY: &str = "no Unicode property or script is called that";

pub fn parse(text: &str) -> Res<Pattern> {
    let clamp = |mut r: Refused| {
        // Report whole characters, inside the pattern.
        r.from = r.from.min(text.len());
        while !text.is_char_boundary(r.from) {
            r.from -= 1;
        }
        r.to = r.to.clamp(r.from, text.len());
        while !text.is_char_boundary(r.to) {
            r.to += 1;
        }
        r
    };
    if text.len() > MAX_BYTES {
        let why = format!("a pattern may be at most {MAX_BYTES} bytes");
        return refuse(MAX_BYTES, text.len(), why).map_err(clamp);
    }
    let mut p = Parser {
        text,
        at: 0,
        flags: Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        sets: HashSet::new(),
        names: vec![],
        has_choice: false,
        has_lazy: false,
        has_multiline: false,
        has_lookahead: false,
        boundaries: [false; 2],
    };
    let root = p.tree().map_err(clamp)?;
    let all = |why: String| refuse(0, text.len(), why);
    if cost(&root) > MAX_NODES {
        return all(format!("the pattern exceeds the {MAX_NODES} node budget"));
    }
    if p.boundaries == [true; 2] {
        return all("mixing Unicode and ASCII word boundaries in one pattern is refused".into());
    }
    if !is_wide_alternation(&root) && classes(&p.sets) + 1 > MAX_CLASSES {
        return all("the pattern names more classes than one mask holds".into());
    }
    let start = starting(&root);
    let front = all_front(&root, true);
    Ok(Pattern {
        mixed_anchor: start == Front::Some || !front,
        root,
        names: p.names,
        has_choice: p.has_choice,
        has_lazy: p.has_lazy,
        has_multiline: p.has_multiline,
        has_lookahead: p.has_lookahead,
    })
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn peek_at(&self, n: usize) -> Option<u8> {
        self.text.as_bytes().get(self.at + n).copied()
    }

    fn next_char(&mut self) -> char {
        let c = self.text[self.at..].chars().next().unwrap();
        self.at += c.len_utf8();
        c
    }

    /// Under `x`, skips space and `#` comments.
    fn skip_space(&mut self) {
        while self.flags.extended
            && let Some(c) = self.text[self.at..].chars().next()
        {
            if c == '#' {
                let rest = &self.text[self.at..];
                self.at += rest.find('\n').unwrap_or(rest.len());
            } else if c.is_whitespace() {
                self.at += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn folded(&self, mut set: ClassUnicode) -> ClassUnicode {
        if !self.flags.icase {
            return set;
        }
        if self.flags.unicode {
            set.case_fold_simple();
            return set;
        }
        for (up, lo) in ('A'..='Z').zip('a'..='z') {
            let has = |c| set.iter().any(|r| r.start() <= c && c <= r.end());
            if has(up) != has(lo) {
                set.union(&class(&[(up, up), (lo, lo)]));
            }
        }
        set
    }

    /// Registers a set; a pattern may only name so many different ones.
    fn intern(&mut self, set: &ClassUnicode) -> Res<()> {
        let k = key(set);
        if !self.sets.contains(&k) {
            if self.sets.len() >= MAX_ATOMS {
                let why = format!("a pattern may name at most {MAX_ATOMS} distinct atoms");
                return refuse(0, self.text.len(), why);
            }
            self.sets.insert(k);
        }
        Ok(())
    }

    fn symbol(&mut self, set: ClassUnicode) -> Res<Part> {
        self.intern(&set)?;
        Ok(Part::Symbol(set))
    }

    fn finish(&mut self, f: Frame) -> Part {
        let mut arms: Vec<Part> = f
            .alts
            .into_iter()
            .map(|mut items| match items.len() {
                0 => Part::Nothing,
                1 => items.pop().unwrap(),
                _ => Part::Series(items),
            })
            .collect();
        if arms.len() == 1 {
            return arms.pop().unwrap();
        }
        self.has_choice = true;
        Part::Choice(arms)
    }

    fn tree(&mut self) -> Res<Part> {
        let mut stack: Vec<Frame> = vec![];
        let mut frame = Frame::new(0, self.flags, Kind::Plain);
        loop {
            self.skip_space();
            match self.peek() {
                None if stack.is_empty() => return Ok(self.finish(frame)),
                None => return refuse(frame.open, self.at, "a group needs `)`"),
                Some(b'|') => {
                    self.at += 1;
                    frame.alts.push(vec![]);
                }
                Some(b'(') => {
                    if let Some(inner) = self.open(stack.len())? {
                        stack.push(std::mem::replace(&mut frame, inner));
                    }
                }
                Some(b')') => {
                    let Some(parent) = stack.pop() else {
                        return refuse(self.at, self.at + 1, "an unmatched `)`");
                    };
                    let done = std::mem::replace(&mut frame, parent);
                    let (kind, open, unicode) = (done.kind, done.open, done.symbol_unicode);
                    let outer = done.outer;
                    let body = self.finish(done);
                    self.at += 1;
                    self.flags = outer;
                    let wrapped = match kind {
                        Kind::Plain => body,
                        Kind::Capture(index) => Part::Capture {
                            index,
                            body: Box::new(body),
                        },
                        Kind::Not => {
                            let Part::Symbol(set) = body else {
                                let why = "an assertion may name one class or scalar, no more";
                                return refuse(open, self.at, why);
                            };
                            self.has_lookahead = true;
                            // An empty set can never match, so it asserts nothing at all.
                            let strict = unicode && !set.ranges().is_empty();
                            Part::Not { set, strict }
                        }
                    };
                    let part = self.quantified(wrapped)?;
                    if kind == Kind::Plain && matches!(part, Part::Symbol(_)) {
                        frame.symbol_unicode = unicode;
                    }
                    frame.push(part);
                }
                Some(b) => {
                    let unicode = self.flags.unicode;
                    let atom = self.atom(b)?;
                    let part = self.quantified(atom)?;
                    if matches!(part, Part::Symbol(_)) {
                        frame.symbol_unicode = unicode;
                    }
                    frame.push(part);
                }
            }
        }
    }

    fn capture(&mut self, open: usize, name: Option<String>) -> Res<Frame> {
        if self.names.len() >= MAX_CAPTURES {
            let why = format!("a pattern may name at most {MAX_CAPTURES} capture groups");
            return refuse(open, open + 1, why);
        }
        self.names.push(name);
        let kind = Kind::Capture(self.names.len());
        Ok(Frame::new(open, self.flags, kind))
    }

    /// Reads `(` and its prefix. `None` means it only changed flags.
    fn open(&mut self, depth: usize) -> Res<Option<Frame>> {
        let open = self.at;
        if depth + 1 >= MAX_DEPTH {
            return refuse(open, open + 1, "groups nest too deep");
        }
        self.at += 1;
        if self.peek() != Some(b'?') {
            return self.capture(open, None).map(Some);
        }
        self.at += 1;
        let plain = |p: &Self, kind| Ok(Some(Frame::new(open, p.flags, kind)));
        match self.peek() {
            Some(b':') => {
                self.at += 1;
                plain(self, Kind::Plain)
            }
            Some(b'i' | b'u' | b's' | b'm' | b'x' | b'U' | b'-' | b'R') => {
                let next = self.inline_flags()?;
                let group = self.peek() == Some(b':');
                self.at += 1;
                let frame = group.then(|| Frame::new(open, self.flags, Kind::Plain));
                self.flags = next;
                Ok(frame)
            }
            Some(b'=') => refuse(
                open,
                self.at + 1,
                "`(?=...)` is refused; only `(?!X)` with one symbol",
            ),
            Some(b'!') => {
                self.at += 1;
                plain(self, Kind::Not)
            }
            Some(b'<') => {
                self.at += 1;
                if let Some(b'=' | b'!') = self.peek() {
                    return refuse(open, self.at + 1, "lookbehind is refused");
                }
                let name = self.group_name(open)?;
                self.capture(open, Some(name)).map(Some)
            }
            Some(b'P') => {
                self.at += 1;
                if self.peek() != Some(b'<') {
                    let why = "only `(?P<name>...)` is supported here";
                    return refuse(open, self.at + 1, why);
                }
                self.at += 1;
                let name = self.group_name(open)?;
                self.capture(open, Some(name)).map(Some)
            }
            _ => refuse(open, self.at + 1, "an unknown group prefix is refused"),
        }
    }

    fn group_name(&mut self, open: usize) -> Res<String> {
        let start = self.at;
        let rest = &self.text[start..];
        let Some(len) = rest.find('>') else {
            self.at = self.text.len();
            return refuse(open, self.at, "a capture group name needs `>`");
        };
        self.at += len;
        if len == 0 {
            let why = "a capture group name may not be empty";
            return refuse(open, self.at + 1, why);
        }
        let name = &rest[..len];
        let valid = name.chars().enumerate().all(|(i, c)| {
            c == '_'
                || c.is_alphabetic()
                || (i > 0 && (c.is_numeric() || matches!(c, '.' | '[' | ']')))
        });
        if !valid {
            return refuse(start, self.at, "invalid capture group name");
        }
        if self.names.iter().any(|n| n.as_deref() == Some(name)) {
            return refuse(start, self.at, "duplicate capture group name");
        }
        self.at += 1;
        Ok(name.to_string())
    }

    fn inline_flags(&mut self) -> Res<Flags> {
        let mut f = self.flags;
        let mut seen = vec![];
        let (mut negate, mut after_dash) = (false, false);
        loop {
            let b = self.peek();
            let here = (self.at, self.at + 1);
            if let Some(b @ (b'i' | b'u' | b's' | b'm' | b'x' | b'U' | b'R')) = b {
                if seen.contains(&b) {
                    return refuse(here.0, here.1, "duplicate flag");
                }
                seen.push(b);
            }
            let flag = match b {
                Some(b'i') => &mut f.icase,
                Some(b'u') => &mut f.unicode,
                Some(b's') => &mut f.dotall,
                Some(b'm') => &mut f.multiline,
                Some(b'R') => &mut f.crlf,
                Some(b'x') => &mut f.extended,
                Some(b'U') => &mut f.swap_greed,
                Some(b'-') => {
                    if negate {
                        let why = "flag negation `-` may appear only once";
                        return refuse(here.0, here.1, why);
                    }
                    negate = true;
                    self.at += 1;
                    continue;
                }
                Some(b':' | b')') => {
                    if negate && !after_dash {
                        let why = "dangling flag negation `-`";
                        return refuse(here.0 - 1, here.0, why);
                    }
                    return Ok(f);
                }
                _ => {
                    let why = "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here";
                    return refuse(here.0, here.1, why);
                }
            };
            *flag = !negate;
            after_dash |= negate;
            self.at += 1;
        }
    }

    /// Reads at most one quantifier after `atom`.
    fn quantified(&mut self, atom: Part) -> Res<Part> {
        self.skip_space();
        let simple = match self.peek() {
            Some(b'?') => Some((0, Some(1))),
            Some(b'*') => Some((0, None)),
            Some(b'+') => Some((1, None)),
            Some(b'{') => None,
            _ => return Ok(atom),
        };
        let (min, max) = match simple {
            Some(b) => {
                self.at += 1;
                b
            }
            None => self.bounds()?,
        };
        self.skip_space();
        let suffix = self.peek();
        let possessive = suffix == Some(b'+');
        let question = suffix == Some(b'?');
        self.at += usize::from(possessive || question);
        if possessive {
            if !matches!(atom, Part::Symbol(_)) {
                let why = "a possessive repeat needs one class or scalar, not a group";
                return refuse(self.at - 1, self.at, why);
            }
            self.has_lookahead = true;
        }
        let lazy = !possessive && question != self.flags.swap_greed;
        self.has_lazy |= lazy;
        Ok(Part::Repeat {
            body: Box::new(atom),
            min,
            max,
            lazy,
            possessive,
        })
    }

    /// Space around a bound's numbers is legal even without `x`.
    fn skip_bound_space(&mut self) {
        self.skip_space();
        let rest = &self.text[self.at..];
        self.at += rest.len() - rest.trim_start().len();
    }

    fn decimal(&mut self) -> Res<Option<u32>> {
        let from = self.at;
        let mut v: Option<u32> = None;
        while let Some(d @ b'0'..=b'9') = self.peek() {
            let next = v
                .unwrap_or(0)
                .checked_mul(10)
                .and_then(|v| v.checked_add(u32::from(d - b'0')));
            if next.is_none() {
                return refuse(from, self.at + 1, "number too big in {} quantifier");
            }
            v = next;
            self.at += 1;
            self.skip_space();
        }
        Ok(v)
    }

    fn bounds(&mut self) -> Res<(u32, Option<u32>)> {
        let from = self.at;
        self.at += 1;
        self.skip_bound_space();
        let min = self.decimal()?;
        self.skip_bound_space();
        let stop = self.peek();
        if !matches!(stop, Some(b'}' | b',')) {
            return refuse(from, self.at, NEEDS_BRACE);
        }
        let Some(min) = min else {
            return refuse(from, self.at + 1, NEEDS_NUMBER);
        };
        self.at += 1;
        let mut max = Some(min);
        if stop == Some(b',') {
            self.skip_space();
            max = None;
            if self.peek() != Some(b'}') {
                self.skip_bound_space();
                max = self.decimal()?;
                if max.is_none() {
                    return refuse(from, self.at, NEEDS_NUMBER);
                }
                self.skip_bound_space();
            }
            if self.peek() != Some(b'}') {
                return refuse(from, self.at, NEEDS_BRACE);
            }
            self.at += 1;
        }
        if max.is_some_and(|m| m < min) {
            let why = "a repetition bound ends before it starts";
            return refuse(from, self.at, why);
        }
        if min > MAX_REPEAT || max.is_some_and(|m| m - min > MAX_REPEAT) {
            let why = format!("a repetition is unrolled and may span at most {MAX_REPEAT}");
            return refuse(from, self.at, why);
        }
        Ok((min, max))
    }

    fn atom(&mut self, b: u8) -> Res<Part> {
        let from = self.at;
        match b {
            b'[' => {
                let set = self.class(0)?;
                self.symbol(set)
            }
            b'.' => {
                self.at += 1;
                let breaks: &[(char, char)] = match (self.flags.dotall, self.flags.crlf) {
                    (true, _) => &[],
                    (_, true) => &[('\n', '\n'), ('\r', '\r')],
                    _ => &[('\n', '\n')],
                };
                self.symbol(negated(class(breaks)))
            }
            b'^' | b'$' => {
                self.at += 1;
                let start = b == b'^';
                if !self.flags.multiline {
                    return Ok(Part::Look(if start { Look::Start } else { Look::End }));
                }
                self.has_multiline = true;
                Ok(Part::Look(match (start, self.flags.crlf) {
                    (true, false) => Look::StartLF,
                    (true, true) => Look::StartCRLF,
                    (false, false) => Look::EndLF,
                    (false, true) => Look::EndCRLF,
                }))
            }
            b'\\' => match self.peek_at(1) {
                Some(b'A') => {
                    self.at += 2;
                    Ok(Part::Look(Look::Start))
                }
                Some(b'z') => {
                    self.at += 2;
                    Ok(Part::Look(Look::End))
                }
                Some(k @ (b'b' | b'B' | b'<' | b'>')) => {
                    self.at += 2;
                    self.word_boundary(k)
                }
                _ => {
                    let item = self.escape()?;
                    let set = if item.scalar.is_some() {
                        self.folded(item.set)
                    } else {
                        item.set
                    };
                    self.symbol(set)
                }
            },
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
                let set = self.folded(class(&[(c, c)]));
                self.symbol(set)
            }
        }
    }

    fn word_boundary(&mut self, letter: u8) -> Res<Part> {
        let unicode = self.flags.unicode;
        let word = self.word();
        self.intern(&word)?;
        self.boundaries[usize::from(unicode)] = true;
        let mut kind = match letter {
            b'b' => "",
            b'B' => "not",
            b'<' => "start",
            _ => "end",
        };
        if letter == b'b' {
            for name in ["start", "end", "start-half", "end-half"] {
                if self.text[self.at..].starts_with(&format!("{{{name}}}")) {
                    kind = name;
                    self.at += name.len() + 2;
                    break;
                }
            }
        }
        Ok(Part::Look(match (kind, unicode) {
            ("", true) => Look::WordUnicode,
            ("", false) => Look::WordAscii,
            ("not", true) => Look::WordUnicodeNegate,
            ("not", false) => Look::WordAsciiNegate,
            ("start", true) => Look::WordStartUnicode,
            ("start", false) => Look::WordStartAscii,
            ("end", true) => Look::WordEndUnicode,
            ("end", false) => Look::WordEndAscii,
            ("start-half", true) => Look::WordStartHalfUnicode,
            ("start-half", false) => Look::WordStartHalfAscii,
            (_, true) => Look::WordEndHalfUnicode,
            (_, false) => Look::WordEndHalfAscii,
        }))
    }

    // ---- Classes and escapes ----

    fn word(&self) -> ClassUnicode {
        self.perl(r"\w", ASCII_WORD)
    }

    fn perl(&self, name: &str, ascii: &[(char, char)]) -> ClassUnicode {
        if self.flags.unicode {
            unicode_class(name).unwrap()
        } else {
            class(ascii)
        }
    }

    fn property_name(&mut self, from: usize) -> Res<String> {
        self.skip_space();
        match self.peek() {
            Some(b) if b.is_ascii_alphabetic() => {
                self.at += 1;
                return Ok(char::from(b).to_string());
            }
            Some(b'{') => self.at += 1,
            _ => {
                let why = "a property is a single letter or `{name}`";
                return refuse(from, self.at, why);
            }
        }
        let mut name = String::new();
        loop {
            self.skip_space();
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

    /// `\p{..}` and `\P{..}`, folded before any negation.
    fn property(&mut self, from: usize, upper: bool) -> Res<ClassUnicode> {
        let raw = self.property_name(from)?;
        let (inner, name) = match raw.strip_prefix('^') {
            Some(n) => (true, n),
            None => (false, &raw[..]),
        };
        let (differs, name) = match name.split_once("!=") {
            Some((k, v)) => (true, format!("{k}={v}")),
            None => (false, name.to_string()),
        };
        if !self.flags.unicode {
            let why = "Unicode property escape is not allowed under `(?-u)`";
            return refuse(from, self.at, why);
        }
        let plain = !name.is_empty() && !name.contains(['{', '}', '^', '\\']);
        let set = plain
            .then(|| unicode_class(&format!("\\p{{{name}}}")))
            .flatten()
            .filter(|s| !s.ranges().is_empty());
        let Some(set) = set else {
            return refuse(from, self.at, NO_PROPERTY);
        };
        let set = self.folded(set);
        Ok(if (upper != inner) != differs {
            negated(set)
        } else {
            set
        })
    }

    fn escape(&mut self) -> Res<Item> {
        let from = self.at;
        self.at += 1;
        let Some(b) = self.peek() else {
            return refuse(from, self.text.len(), "an unknown escape");
        };
        self.at += 1;
        let set = match b {
            b'p' | b'P' => self.property(from, b == b'P')?,
            b'd' => self.perl(r"\d", posix("digit").unwrap()),
            b'D' => negated(self.perl(r"\d", posix("digit").unwrap())),
            b's' => self.perl(r"\s", posix("space").unwrap()),
            b'S' => negated(self.perl(r"\s", posix("space").unwrap())),
            b'w' => self.word(),
            b'W' => negated(self.word()),
            b'b' | b'B' | b'A' | b'z' | b'Z' | b'y' | b'Y' | b'<' | b'>' => {
                let why = "this escape is refused; only classes, `$` and `(?!X)` are read";
                return refuse(from, self.at, why);
            }
            _ => {
                let c = self.escaped_char(b)?;
                return Ok(Item {
                    set: class(&[(c, c)]),
                    scalar: Some(c),
                });
            }
        };
        Ok(Item { set, scalar: None })
    }

    fn escaped_char(&mut self, b: u8) -> Res<char> {
        Ok(match b {
            b'a' => '\x07',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'f' => '\x0c',
            b'v' => '\x0b',
            b'0' => '\0',
            b'x' | b'u' | b'U' => return self.hex(b),
            _ if b.is_ascii() && !b.is_ascii_alphanumeric() => char::from(b),
            _ => return refuse(self.at - 2, self.at, "an unknown escape"),
        })
    }

    fn hex(&mut self, kind: u8) -> Res<char> {
        const TOO_BIG: &str = "hex escape names a scalar past U+10FFFF";
        self.skip_space();
        let braced = self.peek() == Some(b'{');
        let width = match kind {
            b'x' => 2,
            b'u' => 4,
            _ => 8,
        };
        self.at += usize::from(braced);
        let start = self.at;
        let (mut n, mut value) = (0, 0u32);
        while braced || n < width {
            self.skip_space();
            let Some(d) = self.peek().and_then(|b| char::from(b).to_digit(16)) else {
                break;
            };
            if value > 0x10_ffff / 16 {
                return refuse(start, self.at + 1, TOO_BIG);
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
            return refuse(start, self.at, TOO_BIG);
        }
        match char::from_u32(value) {
            Some(c) => Ok(c),
            None => refuse(start, self.at, "hex escape names a UTF-16 surrogate"),
        }
    }

    fn posix_class(&mut self) -> Res<Option<ClassUnicode>> {
        let start = self.at;
        let Some(rest) = self.text[start..].strip_prefix("[:") else {
            return Ok(None);
        };
        let inverted = rest.starts_with('^');
        let rest = &rest[usize::from(inverted)..];
        let Some(end) = rest.find([':', ']', '[', '\n']) else {
            return Ok(None);
        };
        if !rest[end..].starts_with(":]") {
            return Ok(None);
        }
        let to = start + 2 + usize::from(inverted) + end + 2;
        let Some(ranges) = posix(&rest[..end]) else {
            return refuse(start, to, "unknown POSIX character class");
        };
        self.at = to;
        let mut set = self.folded(class(ranges));
        if inverted {
            set.negate();
            if !self.flags.unicode {
                set.intersect(&class(&[('\0', '\x7f')]));
            }
        }
        Ok(Some(set))
    }

    fn class_item(&mut self, depth: usize) -> Res<Item> {
        if self.peek() == Some(b'[') {
            let set = match self.posix_class()? {
                Some(s) => s,
                None => self.class(depth + 1)?,
            };
            return Ok(Item { set, scalar: None });
        }
        if self.peek() == Some(b'\\') {
            return self.escape();
        }
        let c = self.next_char();
        Ok(Item {
            set: class(&[(c, c)]),
            scalar: Some(c),
        })
    }

    fn class(&mut self, depth: usize) -> Res<ClassUnicode> {
        if depth >= MAX_DEPTH {
            return refuse(self.at, self.at + 1, "character classes nest too deep");
        }
        let open = self.at;
        self.at += 1;
        let negate = self.peek() == Some(b'^');
        self.at += usize::from(negate);
        let mut left: Option<(u8, ClassUnicode)> = None;
        let mut cur = ClassUnicode::empty();
        let mut first = true;
        // A leading run of `-` is literal, even where it could spell an operator.
        while self.peek() == Some(b'-') {
            self.at += 1;
            cur.union(&class(&[('-', '-')]));
            first = false;
        }
        let combine = |left: Option<(u8, ClassUnicode)>, cur: ClassUnicode| match left {
            None => cur,
            Some((op, mut l)) => {
                match op {
                    b'&' => l.intersect(&cur),
                    b'-' => l.difference(&cur),
                    _ => l.symmetric_difference(&cur),
                }
                l
            }
        };
        loop {
            let Some(b) = self.peek() else {
                return refuse(open, self.at, "an unclosed character class");
            };
            if b == b']' && !first {
                break;
            }
            first = false;
            if matches!(b, b'&' | b'-' | b'~') && self.peek_at(1) == Some(b) {
                let done = std::mem::replace(&mut cur, ClassUnicode::empty());
                left = Some((b, combine(left, done)));
                self.at += 2;
                continue;
            }
            let item = self.class_item(depth)?;
            let dash = self.at;
            let may_range = item.scalar.is_some() || b == b'\\';
            let is_range = may_range
                && self.peek() == Some(b'-')
                && self.peek_at(1).is_some_and(|n| n != b']' && n != b'-');
            if !is_range {
                cur.union(&match item.scalar {
                    Some(_) => self.folded(item.set),
                    None => item.set,
                });
                continue;
            }
            let Some(lo) = item.scalar else {
                return refuse(dash, dash + 1, RANGE);
            };
            self.at += 1;
            match self.class_item(depth)?.scalar {
                Some(hi) if lo <= hi => cur.union(&self.folded(class(&[(lo, hi)]))),
                _ => return refuse(dash, self.at, RANGE),
            }
        }
        self.at += 1;
        let set = combine(left, cur);
        Ok(if negate { negated(set) } else { set })
    }
}

// ---- Analysis ----

/// Blood's estimate of the unrolled program size.
fn cost(p: &Part) -> u64 {
    match p {
        Part::Nothing => 0,
        Part::Symbol(_) | Part::Look(_) | Part::Not { .. } => 1,
        Part::Capture { body, .. } => cost(body).saturating_add(2),
        Part::Series(v) => v.iter().fold(0, |a, x| a.saturating_add(cost(x))),
        Part::Choice(v) => v
            .iter()
            .fold(v.len() as u64 - 1, |a, x| a.saturating_add(cost(x))),
        Part::Repeat { max: Some(0), .. } => 0,
        Part::Repeat {
            body,
            min,
            max,
            possessive,
            ..
        } => {
            let step = cost(body).max(1);
            let extra = u64::from(*possessive);
            let min = u64::from(*min);
            match max {
                None => (min + 1).saturating_mul(step).saturating_add(1 + extra),
                Some(m) => min
                    .saturating_mul(step)
                    .saturating_add((u64::from(*m) - min).saturating_mul(step + 1))
                    .saturating_add(extra),
            }
        }
    }
}

/// Counts the groups of characters that every set of the pattern treats alike.
fn classes(sets: &HashSet<Vec<(char, char)>>) -> usize {
    let mut cuts = vec![0u32];
    for (lo, hi) in sets.iter().flatten() {
        cuts.push(*lo as u32);
        cuts.push(*hi as u32 + 1);
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.retain(|c| *c <= 0x10_ffff && !(0xd800..0xe000).contains(c));
    let mut kinds = HashSet::new();
    for c in cuts {
        let signature: Vec<bool> = sets
            .iter()
            .map(|s| {
                s.iter()
                    .any(|(lo, hi)| (*lo as u32..=*hi as u32).contains(&c))
            })
            .collect();
        kinds.insert(signature);
    }
    kinds.len()
}

/// An alternation of so many literals that Blood matches it with an automaton of its own.
fn is_wide_alternation(p: &Part) -> bool {
    let literal = |p: &Part| {
        matches!(p, Part::Symbol(_))
            || matches!(p, Part::Series(v) if v.iter().all(|x| matches!(x, Part::Symbol(_))))
    };
    match p {
        Part::Capture { body, .. } => is_wide_alternation(body),
        Part::Choice(v) => v.len() > 64 && v.iter().all(literal),
        _ => false,
    }
}

fn always_empty(p: &Part) -> bool {
    match p {
        Part::Symbol(_) => false,
        Part::Capture { body, .. } => always_empty(body),
        Part::Series(v) | Part::Choice(v) => v.iter().all(always_empty),
        Part::Repeat { body, max, .. } => *max == Some(0) || always_empty(body),
        _ => true,
    }
}

/// Whether every `^` of the pattern sits where only the first byte of the input can be.
fn all_front(p: &Part, front: bool) -> bool {
    match p {
        Part::Look(Look::Start) => front,
        Part::Series(v) => {
            let mut at = front;
            v.iter().all(|x| {
                let ok = all_front(x, at);
                at &= always_empty(x);
                ok
            })
        }
        Part::Choice(v) => v.iter().all(|x| all_front(x, front)),
        Part::Capture { body, .. } => all_front(body, front),
        Part::Repeat { body, max, .. } => {
            *max == Some(0) || all_front(body, front && always_empty(body))
        }
        _ => true,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Front {
    None,
    Some,
    All,
}

/// How many of the ways through a part begin with `^`.
fn starting(p: &Part) -> Front {
    match p {
        Part::Look(Look::Start) => Front::All,
        Part::Capture { body, .. } => starting(body),
        Part::Series(v) => {
            let mut some = Front::None;
            for x in v {
                match starting(x) {
                    Front::All => return Front::All,
                    Front::Some => some = Front::Some,
                    Front::None => {}
                }
                if !always_empty(x) {
                    break;
                }
            }
            some
        }
        Part::Choice(v) => {
            let all: Vec<Front> = v.iter().map(starting).collect();
            if all.iter().all(|f| *f == all[0]) {
                all[0]
            } else {
                Front::Some
            }
        }
        Part::Repeat { max: Some(0), .. } => Front::None,
        Part::Repeat { body, min, .. } => match starting(body) {
            Front::All if *min == 0 => Front::Some,
            f => f,
        },
        _ => Front::None,
    }
}

impl Part {
    pub fn can_match(&self, c: char) -> bool {
        match self {
            Part::Symbol(s) => contains(s, c),
            Part::Series(v) | Part::Choice(v) => v.iter().any(|x| x.can_match(c)),
            Part::Capture { body, .. } => body.can_match(c),
            Part::Repeat { body, max, .. } => *max != Some(0) && body.can_match(c),
            _ => false,
        }
    }

    pub fn has_look(&self, wanted: &dyn Fn(Look) -> bool) -> bool {
        match self {
            Part::Look(l) => wanted(*l),
            Part::Series(v) | Part::Choice(v) => v.iter().any(|x| x.has_look(wanted)),
            Part::Capture { body, .. } | Part::Repeat { body, .. } => body.has_look(wanted),
            _ => false,
        }
    }

    pub fn can_be_empty(&self) -> bool {
        match self {
            Part::Symbol(_) => false,
            Part::Capture { body, .. } => body.can_be_empty(),
            Part::Series(v) => v.iter().all(Part::can_be_empty),
            Part::Choice(v) => v.iter().any(Part::can_be_empty),
            Part::Repeat { body, min, .. } => *min == 0 || body.can_be_empty(),
            _ => true,
        }
    }

    /// The equivalent `regex-syntax` tree. Lookahead has none.
    pub fn to_hir(&self) -> Hir {
        match self {
            Part::Nothing => Hir::empty(),
            Part::Symbol(s) => Hir::class(Class::Unicode(s.clone())),
            Part::Look(l) => Hir::look(*l),
            Part::Series(v) => Hir::concat(v.iter().map(Part::to_hir).collect()),
            Part::Choice(v) => Hir::alternation(v.iter().map(Part::to_hir).collect()),
            Part::Repeat {
                body,
                min,
                max,
                lazy,
                ..
            } => Hir::repetition(Repetition {
                min: *min,
                max: *max,
                greedy: !lazy,
                sub: Box::new(body.to_hir()),
            }),
            Part::Capture { index, body } => Hir::capture(Capture {
                index: *index as u32,
                name: None,
                sub: Box::new(body.to_hir()),
            }),
            Part::Not { .. } => unreachable!("lookahead runs on the Pike VM"),
        }
    }
}

pub fn contains(s: &ClassUnicode, c: char) -> bool {
    s.ranges()
        .binary_search_by(|r| {
            if r.end() < c {
                std::cmp::Ordering::Less
            } else if r.start() > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}
