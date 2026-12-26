//! Regular expressions with Blood's two dialects. Patterns that need lookaround, backreferences,
//! or `\Z` use the PCRE dialect and a bounded backtracker; the rest compile to an automaton.
//! Both share this parser, whose refusals `regex.rs` turns into jq's messages.
use regex_automata::meta;
use regex_automata::{Anchored, Input, MatchKind};
use regex_syntax::hir::{self, Class, ClassUnicode, ClassUnicodeRange, Hir, Look};
use std::collections::HashMap;
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

pub type Span = (usize, usize);
/// Group 0 is the whole match.
pub type Caps = Vec<Option<Span>>;

const MAX_BYTES: usize = 4096;
const MAX_GROUPS: usize = 64;
const MAX_PCRE_GROUPS: usize = 16_384;
const MAX_BOUND: u32 = 4096;
const MAX_PCRE_BOUND: u32 = 65_535;
const MAX_NEST: usize = 31;
const MAX_PCRE_NEST: usize = 249;
const MAX_LOOKBEHIND: usize = 256;
const MAX_OPS: usize = 32_768;
const STEPS: usize = 10_000_000;

type Set = Rc<ClassUnicode>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    Start,
    End,
    /// `\Z` and PCRE's `$`: the end, or before one final newline.
    EndNl,
    LineStart,
    LineEnd,
    /// `\G`.
    Search,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Word {
    Boundary,
    Inside,
    Start,
    End,
    StartHalf,
    EndHalf,
}

#[derive(Clone, Debug)]
enum Part {
    Nothing,
    Sym(Set),
    At(At),
    Word(Word, bool),
    Group(u32, Box<Part>),
    Seq(Vec<Part>),
    Alt(Vec<Part>),
    Repeat {
        body: Box<Part>,
        min: u32,
        max: Option<u32>,
        lazy: bool,
        possessive: bool,
    },
    Atomic(Box<Part>),
    Look {
        ahead: bool,
        positive: bool,
        body: Box<Part>,
    },
    Backref(u32, bool),
    /// `\K`.
    Reset,
    /// `\X`.
    Grapheme,
}

#[derive(Clone, Copy)]
struct Flags {
    icase: bool,
    unicode: bool,
    dotall: bool,
    multiline: bool,
    extended: bool,
    swap: bool,
    crlf: bool,
}

type P<T> = Result<T, String>;

fn no<T>(why: &str) -> P<T> {
    Err(why.into())
}

fn set(ranges: &[(char, char)]) -> ClassUnicode {
    ClassUnicode::new(ranges.iter().map(|(a, b)| ClassUnicodeRange::new(*a, *b)))
}

/// A class from regex-syntax's Unicode tables, such as `\p{L}`.
fn table(pattern: &str) -> Option<ClassUnicode> {
    let hir = regex_syntax::parse(pattern).ok()?;
    match hir.into_kind() {
        hir::HirKind::Class(Class::Unicode(c)) => Some(c),
        hir::HirKind::Literal(l) => {
            let mut it = std::str::from_utf8(&l.0).ok()?.chars();
            let c = it.next().filter(|_| it.next().is_none())?;
            Some(set(&[(c, c)]))
        }
        _ => None,
    }
}

fn known(pattern: &str) -> ClassUnicode {
    // Only called with property names that regex-syntax defines.
    table(pattern).unwrap_or_else(ClassUnicode::empty)
}

fn negate(mut c: ClassUnicode) -> ClassUnicode {
    c.negate();
    c
}

fn both(mut a: ClassUnicode, b: &ClassUnicode) -> ClassUnicode {
    a.union(b);
    a
}

fn hspace(unicode: bool) -> ClassUnicode {
    let mut c = set(&[('\t', '\t'), (' ', ' ')]);
    if unicode {
        c.union(&known(r"\p{Zs}"));
        c.union(&set(&[('\u{180e}', '\u{180e}')]));
    }
    c
}

fn vspace(unicode: bool) -> ClassUnicode {
    let mut c = set(&[('\n', '\r')]);
    if unicode {
        c.union(&set(&[('\u{85}', '\u{85}'), ('\u{2028}', '\u{2029}')]));
    }
    c
}

fn posix(name: &str, unicode: bool) -> Option<ClassUnicode> {
    let punct = &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')];
    if !unicode {
        let r: &[(char, char)] = match name {
            "digit" => &[('0', '9')],
            "space" => &[('\t', '\r'), (' ', ' ')],
            "word" => &[('0', '9'), ('A', 'Z'), ('_', '_'), ('a', 'z')],
            "ascii" => &[('\0', '\x7f')],
            "lower" => &[('a', 'z')],
            "upper" => &[('A', 'Z')],
            "graph" => &[('!', '~')],
            "print" => &[(' ', '~')],
            "alnum" => &[('0', '9'), ('A', 'Z'), ('a', 'z')],
            "alpha" => &[('A', 'Z'), ('a', 'z')],
            "blank" => &[('\t', '\t'), (' ', ' ')],
            "cntrl" => &[('\0', '\x1f'), ('\x7f', '\x7f')],
            "punct" => punct,
            "xdigit" => &[('0', '9'), ('A', 'F'), ('a', 'f')],
            _ => return None,
        };
        return Some(set(r));
    }
    // PCRE2 leaves some format characters out of `graph` and `print`.
    let graph = || {
        let mut c = known(r"[\p{L}\p{M}\p{N}\p{P}\p{S}\p{Cf}\p{Co}]");
        c.difference(&set(&[
            ('\u{61c}', '\u{61c}'),
            ('\u{180e}', '\u{180e}'),
            ('\u{2066}', '\u{2069}'),
        ]));
        c
    };
    Some(match name {
        "alpha" => known(r"\p{L}"),
        "alnum" => known(r"[\p{L}\p{N}]"),
        "ascii" => set(&[('\0', '\x7f')]),
        "blank" => hspace(true),
        "cntrl" => known(r"\p{Cc}"),
        "digit" => known(r"\d"),
        "graph" => graph(),
        "lower" => known(r"\p{Ll}"),
        "print" => both(graph(), &known(r"\p{Zs}")),
        "punct" => both(known(r"\p{P}"), &set(punct)),
        "space" => known(r"\s"),
        "upper" => known(r"\p{Lu}"),
        "word" => known(r"\w"),
        "xdigit" => known(r"\p{Hex_Digit}"),
        _ => return None,
    })
}

struct Parser<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
    pcre: bool,
    f: Flags,
    nest: usize,
    in_look: bool,
    names: Vec<String>,
    /// Groups opened so far; alternatives of `(?|...)` count from the same number.
    count: usize,
    reset: bool,
    by_name: HashMap<String, u32>,
    /// Named references, resolved once every group is known.
    refs: Vec<(u32, String)>,
    max_ref: u32,
}

const RANGE: &str = "a class range needs one scalar on each side, in order";
const OPEN_CLASS: &str = "an unclosed character class";
const BIG: &str = "number too big in {} quantifier";

/// Either one scalar, which can end a range, or a set.
struct Item(ClassUnicode, Option<char>);

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn peek_at(&self, n: usize) -> Option<u8> {
        self.b.get(self.i + n).copied()
    }
    fn char(&mut self) -> char {
        let c = self.s[self.i..].chars().next().unwrap_or('\0');
        self.i += c.len_utf8();
        c
    }
    fn eat(&mut self, c: u8) -> bool {
        let hit = self.peek() == Some(c);
        self.i += usize::from(hit);
        hit
    }

    fn gap(&mut self) {
        while self.f.extended {
            match self.peek() {
                Some(9..=13 | b' ') => self.i += 1,
                Some(b'#') => {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.i += 1;
                    }
                }
                Some(c) if c >= 128 && !self.pcre => {
                    let c = self.s[self.i..].chars().next();
                    match c.filter(|c| c.is_whitespace()) {
                        Some(c) => self.i += c.len_utf8(),
                        None => return,
                    }
                }
                _ => return,
            }
        }
    }

    fn fold(&self, mut c: ClassUnicode) -> ClassUnicode {
        if self.f.icase {
            if self.f.unicode {
                // The simple case folding table is compiled in.
                let _ = c.try_case_fold_simple();
            } else {
                let mut ascii = c.clone();
                ascii.intersect(&set(&[('\0', '\x7f')]));
                let _ = ascii.try_case_fold_simple();
                ascii.intersect(&set(&[('\0', '\x7f')]));
                c.union(&ascii);
            }
        }
        c
    }
    fn sym(&self, c: ClassUnicode) -> Part {
        Part::Sym(Rc::new(self.fold(c)))
    }

    fn alternatives(&mut self, reset: bool) -> P<Part> {
        let first = self.count;
        let mut most = first;
        let mut arms = vec![];
        let mut items = vec![];
        loop {
            self.gap();
            match self.peek() {
                None | Some(b')') => break,
                Some(b'|') => {
                    self.i += 1;
                    arms.push(seq(std::mem::take(&mut items)));
                    if reset {
                        most = most.max(self.count);
                        self.count = first;
                    }
                }
                _ => self.item(&mut items)?,
            }
        }
        arms.push(seq(items));
        self.count = most.max(self.count);
        Ok(if arms.len() == 1 {
            arms.swap_remove(0)
        } else {
            Part::Alt(arms)
        })
    }

    fn item(&mut self, items: &mut Vec<Part>) -> P<()> {
        if self.pcre && self.peek() == Some(b'\\') {
            match self.peek_at(1) {
                Some(b'E') => {
                    self.i += 2;
                    return Ok(());
                }
                Some(b'Q') => {
                    self.i += 2;
                    let rest = &self.s[self.i..];
                    let text = rest.split("\\E").next().unwrap_or(rest);
                    self.i += text.len();
                    self.i += if self.s[self.i..].starts_with("\\E") {
                        2
                    } else {
                        0
                    };
                    let mut last = None;
                    for c in text.chars() {
                        items.extend(last.replace(self.sym(set(&[(c, c)]))));
                    }
                    if let Some(p) = last {
                        items.push(self.quantified(p)?);
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
        let atom = if self.peek() == Some(b'(') {
            match self.group()? {
                Some(p) => p,
                None => return Ok(()),
            }
        } else {
            self.atom()?
        };
        items.push(self.quantified(atom)?);
        Ok(())
    }

    fn capture(&mut self, name: String) -> P<u32> {
        let max = if self.pcre {
            MAX_PCRE_GROUPS
        } else {
            MAX_GROUPS
        };
        if self.count >= max {
            return Err(if self.pcre {
                "too many capture groups".into()
            } else {
                format!("a pattern may name at most {max} capture groups")
            });
        }
        self.count += 1;
        let idx = self.count as u32;
        if !name.is_empty() {
            let old = self.by_name.insert(name.clone(), idx);
            if old.is_some_and(|i| i != idx) {
                return no("duplicate capture group name");
            }
        }
        match self.names.get_mut(self.count - 1) {
            Some(n) if n.is_empty() => *n = name,
            Some(_) => {}
            None => self.names.push(name),
        }
        Ok(idx)
    }

    fn name(&mut self) -> P<String> {
        let start = self.i;
        while self.peek().is_some_and(|c| c != b'>') {
            self.i += 1;
        }
        if self.peek().is_none() {
            return no("a capture group name needs `>`");
        }
        let n = &self.s[start..self.i];
        self.i += 1;
        if n.is_empty() {
            return no("a capture group name may not be empty");
        }
        if self.pcre {
            let ok = |(i, c): (usize, char)| {
                c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())
            };
            if !n.chars().enumerate().all(ok) {
                return no("a capture group name must match [A-Za-z_][A-Za-z0-9_]*");
            }
        } else {
            let ok = |(i, c): (usize, char)| {
                c == '_'
                    || c.is_alphabetic()
                    || (i > 0 && (c.is_alphanumeric() || matches!(c, '.' | '[' | ']')))
            };
            if !n.chars().enumerate().all(ok) {
                return no("invalid capture group name");
            }
        }
        Ok(n.into())
    }

    /// A parenthesis: `None` when it only changed the flags or was a comment.
    fn group(&mut self) -> P<Option<Part>> {
        self.i += 1;
        if !self.pcre && self.nest >= MAX_NEST {
            return no("groups nest too deep");
        }
        let deep = self.pcre && self.nest >= MAX_PCRE_NEST;
        const DEEP: &str = "parentheses are too deeply nested";
        if self.peek() != Some(b'?') {
            if deep {
                return no(DEEP);
            }
            let idx = self.capture(String::new())?;
            let body = self.close(self.f)?;
            return Ok(Some(Part::Group(idx, Box::new(body))));
        }
        self.i += 1;
        let kind = self.peek();
        if self.pcre && kind == Some(b'#') {
            self.i += 1;
            while let Some(c) = self.peek() {
                self.i += if c == b'\\' { 2 } else { 1 };
                if c == b')' {
                    return Ok(None);
                }
            }
            return no("an unclosed inline comment `(?#...)`");
        }
        if kind.is_some_and(|c| b"iusmxU-".contains(&c)) || (!self.pcre && kind == Some(b'R')) {
            let next = self.flags()?;
            if self.eat(b')') {
                self.f = next;
                return Ok(None);
            }
            self.i += 1;
            if deep {
                return no(DEEP);
            }
            return Ok(Some(self.close(next)?));
        }
        if deep {
            return no(DEEP);
        }
        let look = |ahead, positive| (ahead, positive);
        let behind = self.peek_at(1);
        let (skip, look) = match kind {
            Some(b':') => {
                self.i += 1;
                return Ok(Some(self.close(self.f)?));
            }
            Some(b'|') if self.pcre => {
                self.i += 1;
                self.reset = true;
                return Ok(Some(self.close_with(self.f, true)?));
            }
            Some(b'>') if self.pcre => {
                self.i += 1;
                return Ok(Some(Part::Atomic(Box::new(self.close(self.f)?))));
            }
            Some(b'=') => (1, look(true, true)),
            Some(b'!') => (1, look(true, false)),
            Some(b'<') if behind == Some(b'=') => (2, look(false, true)),
            Some(b'<') if behind == Some(b'!') => (2, look(false, false)),
            Some(b'<') => {
                self.i += 1;
                return self.named();
            }
            Some(b'P') => {
                self.i += 1;
                if self.pcre && self.eat(b'=') {
                    let start = self.i;
                    while self.peek().is_some_and(|c| c != b')') {
                        self.i += 1;
                    }
                    let name = self.s[start..self.i].to_string();
                    if !self.eat(b')') || name.is_empty() {
                        return no("named backreference needs `(?P=name)`");
                    }
                    return Ok(Some(self.reference(0, name)));
                }
                if !self.eat(b'<') {
                    return no("only `(?P<name>...)` and `(?P=name)` are supported here");
                }
                return self.named();
            }
            _ => return no("an unknown group prefix is refused"),
        };
        if !self.pcre {
            // `needs_pcre` sends every lookaround to the other dialect.
            return no("lookaround is refused");
        }
        self.i += skip;
        let (ahead, positive) = look;
        let outer = std::mem::replace(&mut self.in_look, true);
        let body = self.close(self.f)?;
        self.in_look = outer;
        Ok(Some(Part::Look {
            ahead,
            positive,
            body: Box::new(body),
        }))
    }

    fn named(&mut self) -> P<Option<Part>> {
        let name = self.name()?;
        let idx = self.capture(name)?;
        let body = self.close(self.f)?;
        Ok(Some(Part::Group(idx, Box::new(body))))
    }

    /// The body of a group and its `)`, under `inner` flags.
    fn close(&mut self, inner: Flags) -> P<Part> {
        self.close_with(inner, false)
    }

    fn close_with(&mut self, inner: Flags, reset: bool) -> P<Part> {
        let outer = std::mem::replace(&mut self.f, inner);
        self.nest += 1;
        let body = self.alternatives(reset)?;
        self.nest -= 1;
        self.f = outer;
        if !self.eat(b')') {
            return no("a group needs `)`");
        }
        Ok(body)
    }

    fn flags(&mut self) -> P<Flags> {
        let mut f = self.f;
        let (mut neg, mut after, mut seen) = (false, false, vec![]);
        loop {
            let c = self.peek();
            if let Some(c) = c.filter(|c| !self.pcre && b"iusmxUR".contains(c)) {
                if seen.contains(&c) {
                    return no("duplicate flag");
                }
                seen.push(c);
            }
            let slot = match c {
                Some(b'i') => &mut f.icase,
                Some(b'u') => &mut f.unicode,
                Some(b's') => &mut f.dotall,
                Some(b'm') => &mut f.multiline,
                Some(b'R') if !self.pcre => &mut f.crlf,
                Some(b'x') => &mut f.extended,
                Some(b'U') => &mut f.swap,
                Some(b'-') if neg => return no("flag negation `-` may appear only once"),
                Some(b'-') => {
                    neg = true;
                    self.i += 1;
                    continue;
                }
                Some(b':' | b')') => {
                    if neg && !after {
                        return no("dangling flag negation `-`");
                    }
                    return Ok(f);
                }
                _ => return no("only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here"),
            };
            *slot = !neg;
            after |= neg;
            self.i += 1;
        }
    }

    fn quantified(&mut self, atom: Part) -> P<Part> {
        self.gap();
        if self.pcre {
            while self.s[self.i..].starts_with("\\E") {
                self.i += 2;
            }
        }
        let (min, max) = match self.peek() {
            Some(b'{') if !self.pcre || self.is_bound() => self.bound()?,
            Some(c @ (b'?' | b'*' | b'+')) => {
                self.i += 1;
                (u32::from(c == b'+'), (c == b'?').then_some(1))
            }
            _ => return Ok(atom),
        };
        self.gap();
        let possessive = self.eat(b'+');
        let q = !possessive && self.eat(b'?');
        if possessive && !self.pcre && !matches!(atom, Part::Sym(_)) {
            return no("a possessive repeat needs one class or scalar, not a group");
        }
        if self.pcre {
            self.gap();
            let next = self.peek();
            if matches!(next, Some(b'*' | b'+' | b'?')) || (next == Some(b'{') && self.is_bound()) {
                return no("quantifier does not follow a repeatable item");
            }
        }
        Ok(Part::Repeat {
            body: Box::new(atom),
            min,
            max,
            lazy: !possessive && (q != self.f.swap),
            possessive,
        })
    }

    /// PCRE reads other braces as literals.
    fn is_bound(&self) -> bool {
        let rest = &self.s[self.i + 1..];
        let Some((body, _)) = rest.split_once('}') else {
            return false;
        };
        let num = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
        match body.split_once(',') {
            Some((a, b)) => num(a) && num(b) && !(a.is_empty() && b.is_empty()),
            None => num(body) && !body.is_empty(),
        }
    }

    fn decimal(&mut self) -> P<Option<u32>> {
        let start = self.i;
        let mut v = 0u32;
        while let Some(c) = self.peek().filter(u8::is_ascii_digit) {
            let next = v
                .checked_mul(10)
                .and_then(|v| v.checked_add(u32::from(c - b'0')));
            v = next.ok_or(BIG)?;
            self.i += 1;
            if !self.pcre {
                self.gap();
            }
        }
        Ok((self.i > start).then_some(v))
    }

    fn spaces(&mut self) {
        self.gap();
        while let Some(c) = self.s[self.i..]
            .chars()
            .next()
            .filter(|c| c.is_whitespace())
        {
            if self.pcre {
                return;
            }
            self.i += c.len_utf8();
        }
    }

    fn bound(&mut self) -> P<(u32, Option<u32>)> {
        const NUMBER: &str = "a repetition bound needs a number";
        const BRACE: &str = "a repetition bound needs `}`";
        self.i += 1;
        self.spaces();
        let min = self.decimal()?;
        self.spaces();
        let limit = if self.pcre { MAX_PCRE_BOUND } else { MAX_BOUND };
        let (min, max) = match self.peek() {
            Some(b'}') => {
                let m = min.ok_or(NUMBER)?;
                (m, Some(m))
            }
            Some(b',') => {
                if min.is_none() && !self.pcre {
                    return no(NUMBER);
                }
                self.i += 1;
                self.gap();
                let mut max = None;
                if self.peek() != Some(b'}') {
                    self.spaces();
                    max = Some(self.decimal()?.ok_or(NUMBER)?);
                    self.spaces();
                }
                if self.peek() != Some(b'}') {
                    return no(BRACE);
                }
                (min.unwrap_or(0), max)
            }
            _ => return no(BRACE),
        };
        if self.pcre && (min > limit || max.is_some_and(|m| m > limit)) {
            return no(BIG);
        }
        if max.is_some_and(|m| m < min) {
            return no("a repetition bound ends before it starts");
        }
        if min > limit || max.is_some_and(|m| m - min > limit) {
            return Err(format!(
                "a repetition is unrolled and may span at most {MAX_BOUND}"
            ));
        }
        self.i += 1;
        Ok((min, max))
    }

    fn reference(&mut self, idx: u32, name: String) -> Part {
        let id = if name.is_empty() {
            self.max_ref = self.max_ref.max(idx);
            idx
        } else {
            // A placeholder above every group number, fixed after parsing.
            self.refs.push((0, name));
            u32::MAX - (self.refs.len() as u32 - 1)
        };
        Part::Backref(id, self.f.icase)
    }

    fn atom(&mut self) -> P<Part> {
        let Some(c) = self.peek() else {
            return no("the pattern ends where an atom belongs");
        };
        match c {
            b'[' => {
                let c = self.class(0)?;
                Ok(Part::Sym(Rc::new(c)))
            }
            b'.' => {
                self.i += 1;
                let breaks: &[(char, char)] = if self.f.dotall {
                    &[]
                } else if self.f.crlf {
                    &[('\n', '\n'), ('\r', '\r')]
                } else {
                    &[('\n', '\n')]
                };
                Ok(Part::Sym(Rc::new(negate(set(breaks)))))
            }
            b'^' | b'$' => {
                self.i += 1;
                Ok(Part::At(match (c, self.f.multiline) {
                    (b'^', false) => At::Start,
                    (b'^', true) => At::LineStart,
                    (_, true) => At::LineEnd,
                    _ if self.pcre => At::EndNl,
                    _ => At::End,
                }))
            }
            b'\\' => self.escape_atom(),
            b'*' | b'+' | b'?' => no("a repetition has nothing before it to repeat"),
            b'{' if !self.pcre || self.is_bound() => {
                no("a repetition bound has nothing before it to repeat")
            }
            _ => {
                let c = self.char();
                Ok(self.sym(set(&[(c, c)])))
            }
        }
    }

    fn escape_atom(&mut self) -> P<Part> {
        let next = self.peek_at(1);
        let take = |p: &mut Self, n: usize, part: Part| {
            p.i += n;
            Ok(part)
        };
        match next {
            Some(b'A') => return take(self, 2, Part::At(At::Start)),
            Some(b'z') => return take(self, 2, Part::At(At::End)),
            Some(b'b') => {
                self.i += 2;
                let mut kind = Word::Boundary;
                if !self.pcre {
                    for (name, k) in [
                        ("{start}", Word::Start),
                        ("{end}", Word::End),
                        ("{start-half}", Word::StartHalf),
                        ("{end-half}", Word::EndHalf),
                    ] {
                        if self.s[self.i..].starts_with(name) {
                            self.i += name.len();
                            kind = k;
                        }
                    }
                }
                return Ok(Part::Word(kind, self.f.unicode));
            }
            Some(b'B') => return take(self, 2, Part::Word(Word::Inside, self.f.unicode)),
            Some(b'<') if !self.pcre => {
                return take(self, 2, Part::Word(Word::Start, self.f.unicode));
            }
            Some(b'>') if !self.pcre => {
                return take(self, 2, Part::Word(Word::End, self.f.unicode));
            }
            _ => {}
        }
        if self.pcre
            && let Some(n) = next
        {
            match n {
                b'Z' => return take(self, 2, Part::At(At::EndNl)),
                b'G' => return take(self, 2, Part::At(At::Search)),
                b'X' => return take(self, 2, Part::Grapheme),
                b'K' if self.in_look => return no("\\K is not allowed in lookarounds"),
                b'K' => return take(self, 2, Part::Reset),
                b'R' => {
                    let one = |c| Part::Sym(Rc::new(set(&[(c, c)])));
                    let pair = Part::Seq(vec![one('\r'), one('\n')]);
                    let any = Part::Sym(Rc::new(vspace(self.f.unicode)));
                    let alt = Part::Alt(vec![pair, any]);
                    return take(self, 2, Part::Atomic(Box::new(alt)));
                }
                b'0'..=b'9' => return self.numbered(n),
                b'g' | b'k' => {
                    if let Some(p) = self.named_reference(n)? {
                        return Ok(p);
                    }
                }
                _ => {}
            }
        }
        let Item(c, one) = self.escape()?;
        Ok(if one.is_some() {
            self.sym(c)
        } else {
            Part::Sym(Rc::new(c))
        })
    }

    fn octal(&mut self, first: usize, max: usize) -> P<Part> {
        let (mut v, mut i) = (0, first);
        while i < first + max && matches!(self.b.get(i), Some(b'0'..=b'7')) {
            v = v * 8 + u32::from(self.b[i] - b'0');
            i += 1;
        }
        self.i = i;
        if !self.f.unicode && v > 255 {
            return no("octal escape value is greater than 0xFF");
        }
        let c = char::from_u32(v).unwrap_or('\0');
        Ok(self.sym(set(&[(c, c)])))
    }

    /// `\1`: a reference when the group exists or the number is below ten, otherwise octal.
    fn numbered(&mut self, n: u8) -> P<Part> {
        if n == b'0' {
            return self.octal(self.i + 1, 3);
        }
        let digits = self.s[self.i + 1..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let v: Option<u32> = self.s[self.i + 1..self.i + 1 + digits].parse().ok();
        let v = v.filter(|v| *v <= 65_535);
        if digits == 1 || n >= b'8' || v.is_some_and(|v| v as usize <= self.count) {
            self.i += 1 + digits;
            let v = v.ok_or("subpattern number is too big")?;
            return Ok(self.reference(v, String::new()));
        }
        self.octal(self.i + 1, 3)
    }

    fn named_reference(&mut self, n: u8) -> P<Option<Part>> {
        const NEED: &str = "a `\\g` backreference needs a group number or name";
        const ZERO: &str = "a `\\g` backreference needs a nonzero group number";
        let open = self.peek_at(2);
        let close = match open {
            Some(b'<') => b'>',
            Some(b'\'') => b'\'',
            Some(b'{') => b'}',
            _ => 0,
        };
        if n == b'k' {
            if close == 0 {
                return Ok(None);
            }
            self.i += 3;
            return match self.until(close) {
                Some(name) => Ok(Some(self.reference(0, name))),
                None => no("named backreference needs `\\k<name>` or `\\k'name'`"),
            };
        }
        if matches!(open, Some(b'<' | b'\'')) {
            return no("subroutine calls (`\\g<...>` / `\\g'...'`) are not supported");
        }
        let bare = open.is_some_and(|c| c.is_ascii_digit() || c == b'+' || c == b'-');
        if close == 0 && !bare {
            return Ok(None);
        }
        self.i += 2 + usize::from(close != 0);
        let sign = self.peek().filter(|c| matches!(c, b'+' | b'-'));
        self.i += usize::from(sign.is_some());
        if sign.is_none() && !self.peek().is_some_and(|c| c.is_ascii_digit()) {
            return match self.until(close) {
                Some(name) => Ok(Some(self.reference(0, name))),
                None => no(NEED),
            };
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let digits = &self.s[start..self.i];
        if digits.is_empty() {
            return no(NEED);
        }
        let v: u32 = digits.parse().unwrap_or(u32::MAX);
        if v > 65_535 {
            return no("subpattern number is too big");
        }
        if close != 0 && !self.eat(close) {
            return no("a `\\g` backreference needs a closing delimiter");
        }
        if v == 0 {
            return no(ZERO);
        }
        let groups = self.count as u32;
        let v = match sign {
            Some(b'-') if v > groups => {
                return no("backreference to non-existent capture group");
            }
            Some(b'-') => groups + 1 - v,
            Some(_) => groups + v,
            None => v,
        };
        Ok(Some(self.reference(v, String::new())))
    }

    fn until(&mut self, close: u8) -> Option<String> {
        let n = self.b[self.i..]
            .iter()
            .position(|c| *c == close)
            .filter(|n| *n > 0)?;
        let name = self.s[self.i..self.i + n].to_string();
        self.i += n + 1;
        Some(name)
    }

    fn word_set(&self) -> ClassUnicode {
        if !self.f.unicode {
            return posix("word", false).unwrap_or_else(ClassUnicode::empty);
        }
        if self.pcre {
            return known(r"[\p{L}\p{Mn}\p{N}\p{Pc}]");
        }
        known(r"\w")
    }

    /// An escape that names characters, inside or outside a class.
    fn escape(&mut self) -> P<Item> {
        const UNKNOWN: &str = "an unknown escape";
        self.i += 1;
        let Some(c) = self.peek() else {
            return no(UNKNOWN);
        };
        self.i += 1;
        let u = self.f.unicode;
        let many = |c, neg| Ok(Item(if neg { negate(c) } else { c }, None));
        let ascii = |n: &str| posix(n, false).unwrap_or_else(ClassUnicode::empty);
        let one = match c {
            b'p' | b'P' => return self.property(c == b'P'),
            b'd' | b'D' => return many(if u { known(r"\d") } else { ascii("digit") }, c == b'D'),
            b's' | b'S' => return many(if u { known(r"\s") } else { ascii("space") }, c == b'S'),
            b'w' | b'W' => return many(self.word_set(), c == b'W'),
            b'h' | b'H' if self.pcre => return many(hspace(u), c == b'H'),
            b'v' | b'V' if self.pcre => return many(vspace(u), c == b'V'),
            b'b' | b'B' | b'A' | b'z' | b'Z' | b'y' | b'Y' => {
                return no("this escape is refused; only classes, `$` and `(?!X)` are read");
            }
            b'<' | b'>' if !self.pcre => {
                return no("this escape is refused; only classes, `$` and `(?!X)` are read");
            }
            b'a' => '\x07',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'f' => '\x0c',
            b'v' => '\x0b',
            b'0'..=b'7' if self.pcre => {
                let start = self.i - 1;
                let n = self.b[start..].iter().take(3);
                let n = n.take_while(|c| matches!(c, b'0'..=b'7')).count();
                self.i = start + n;
                let v = u32::from_str_radix(&self.s[start..start + n], 8).unwrap_or(0);
                char::from_u32(v).unwrap_or('\0')
            }
            b'8' | b'9' if self.pcre => char::from(c),
            b'0' => '\0',
            b'x' | b'u' | b'U' => self.hex(c)?,
            c if c < 128 && !c.is_ascii_alphanumeric() => char::from(c),
            _ => return no(UNKNOWN),
        };
        Ok(Item(set(&[(one, one)]), Some(one)))
    }

    fn hex(&mut self, kind: u8) -> P<char> {
        const PAST: &str = "hex escape names a scalar past U+10FFFF";
        let braced = self.peek() == Some(b'{') && (kind != b'U' || !self.pcre);
        let width = match kind {
            b'x' => 2,
            b'u' => 4,
            _ => 8,
        };
        self.i += usize::from(braced);
        let (mut n, mut v) = (0, 0u32);
        while braced || n < width {
            if !self.pcre {
                self.gap();
            }
            let Some(d) = self.peek().and_then(|c| char::from(c).to_digit(16)) else {
                break;
            };
            if v > 0x10_ffff / 16 {
                return no(PAST);
            }
            v = v * 16 + d;
            n += 1;
            self.i += 1;
        }
        if braced {
            if n == 0 || !self.eat(b'}') {
                return no("braced hex escape needs one or more hexadecimal digits");
            }
        } else if n != width {
            return Err(format!("hex escape needs {width} hexadecimal digits"));
        }
        if v > 0x10_ffff {
            return no(PAST);
        }
        char::from_u32(v).ok_or_else(|| "hex escape names a UTF-16 surrogate".into())
    }

    fn property(&mut self, neg: bool) -> P<Item> {
        if !self.pcre {
            self.gap();
        }
        let name = match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => {
                self.i += 1;
                char::from(c).to_string()
            }
            Some(b'{') => {
                self.i += 1;
                let rest = &self.s[self.i..];
                let Some(n) = rest.find('}') else {
                    return no("a property needs `}`");
                };
                self.i += n + 1;
                rest[..n].to_string()
            }
            _ => return no("a property is a single letter or `{name}`"),
        };
        if !self.f.unicode {
            return no("Unicode property escape is not allowed under `(?-u)`");
        }
        let (inner, name) = match name.strip_prefix('^') {
            Some(n) => (true, n.to_string()),
            None => (false, name),
        };
        let (not_eq, name) = match name.split_once("!=") {
            Some((a, b)) => (true, format!("{a}={b}")),
            None => (false, name),
        };
        let clean = name.bytes().all(|c| c != b'\\' && c != b'{' && c != b'}');
        // PCRE2 reads a bare script name as its extensions.
        let found = Some(&name)
            .filter(|n| clean && !n.is_empty())
            .and_then(|n| {
                let ext = table(&format!("\\p{{scx={n}}}")).filter(|_| self.pcre);
                ext.or_else(|| table(&format!("\\p{{{n}}}")))
            });
        let Some(c) = found else {
            return no("no Unicode property or script is called that");
        };
        let c = self.fold(c);
        let neg = (neg != inner) != not_eq;
        Ok(Item(if neg { negate(c) } else { c }, None))
    }

    fn class(&mut self, depth: usize) -> P<ClassUnicode> {
        if depth > MAX_NEST {
            return no("character classes nest too deep");
        }
        self.i += 1;
        let neg = self.eat(b'^');
        let mut acc = ClassUnicode::empty();
        let mut op = 0u8;
        let mut cur = ClassUnicode::empty();
        let mut first = true;
        let dash = set(&[('-', '-')]);
        let apply = |op, mut acc: ClassUnicode, cur: ClassUnicode| match op {
            b'&' => {
                acc.intersect(&cur);
                acc
            }
            b'-' => {
                acc.difference(&cur);
                acc
            }
            b'~' => {
                acc.symmetric_difference(&cur);
                acc
            }
            _ => cur,
        };
        while !self.pcre && self.eat(b'-') {
            cur.union(&dash);
            first = false;
        }
        loop {
            if self.pcre {
                while self.s[self.i..].starts_with("\\E") {
                    self.i += 2;
                }
                if self.s[self.i..].starts_with("\\Q") {
                    self.i += 2;
                    let rest = &self.s[self.i..];
                    let Some((text, _)) = rest.split_once("\\E") else {
                        return no(OPEN_CLASS);
                    };
                    for c in text.chars() {
                        cur.union(&self.fold(set(&[(c, c)])));
                        first = false;
                    }
                    self.i += text.len() + 2;
                    continue;
                }
            }
            let Some(b) = self.peek() else {
                return no(OPEN_CLASS);
            };
            if b == b']' && !first {
                break;
            }
            if !self.pcre && matches!(b, b'&' | b'-' | b'~') && self.peek_at(1) == Some(b) {
                acc = apply(op, acc, std::mem::replace(&mut cur, ClassUnicode::empty()));
                op = b;
                self.i += 2;
                first = false;
                continue;
            }
            let Item(lo_set, lo) = self.class_item(depth)?;
            first = false;
            let after = self.peek_at(1);
            let ranged = (lo.is_some() || (!self.pcre && b == b'\\'))
                && self.peek() == Some(b'-')
                && after.is_some_and(|c| c != b']' && (self.pcre || c != b'-'));
            if !ranged {
                let c = if lo.is_some() {
                    self.fold(lo_set)
                } else {
                    lo_set
                };
                cur.union(&c);
                continue;
            }
            let Some(lo) = lo else {
                return no(RANGE);
            };
            self.i += 1;
            let Item(_, hi) = self.class_item(depth)?;
            let Some(hi) = hi.filter(|hi| *hi >= lo) else {
                return no(RANGE);
            };
            cur.union(&self.fold(set(&[(lo, hi)])));
        }
        self.i += 1;
        let c = apply(op, acc, cur);
        Ok(if neg { negate(c) } else { c })
    }

    fn class_item(&mut self, depth: usize) -> P<Item> {
        match self.peek() {
            None => no(OPEN_CLASS),
            Some(b'[') => {
                if let Some(c) = self.posix_class()? {
                    return Ok(Item(c, None));
                }
                if self.pcre {
                    self.i += 1;
                    return Ok(Item(set(&[('[', '[')]), Some('[')));
                }
                Ok(Item(self.class(depth + 1)?, None))
            }
            Some(b'\\') => self.escape(),
            Some(_) => {
                let c = self.char();
                Ok(Item(set(&[(c, c)]), Some(c)))
            }
        }
    }

    fn posix_class(&mut self) -> P<Option<ClassUnicode>> {
        let Some(rest) = self.s[self.i..].strip_prefix("[:") else {
            return Ok(None);
        };
        let neg = rest.starts_with('^');
        let rest = &rest[usize::from(neg)..];
        let n = rest.find([':', ']', '[', '\n']).unwrap_or(rest.len());
        if !rest[n..].starts_with(":]") {
            return Ok(None);
        }
        let Some(c) = posix(&rest[..n], self.f.unicode) else {
            return no("unknown POSIX character class");
        };
        self.i += 2 + usize::from(neg) + n + 2;
        let c = self.fold(c);
        Ok(Some(if neg { negate(c) } else { c }))
    }
}

fn seq(mut items: Vec<Part>) -> Part {
    match items.len() {
        0 => Part::Nothing,
        1 => items.swap_remove(0),
        _ => Part::Seq(items),
    }
}

// ---- choosing the dialect

/// Whether the pattern uses syntax that only the backtracking dialect reads.
fn needs_pcre(p: &str) -> bool {
    let (found, nested) = scan(p, false);
    // `[` inside a class opens a nested class only if that leaves the pattern well formed.
    found || (nested && scan(p, true).0)
}

fn rust_bound(b: &[u8]) -> bool {
    let trim = |b: &[u8]| b.iter().copied().filter(|c| *c != b' ').collect::<Vec<_>>();
    let Some(end) = memchr::memchr(b'}', b) else {
        return false;
    };
    let body = trim(&b[1..end]);
    let n = body.iter().take_while(|c| c.is_ascii_digit()).count();
    let rest = &body[n..];
    n > 0 && (rest.is_empty() || (rest[0] == b',' && rest[1..].iter().all(u8::is_ascii_digit)))
}

fn scan(p: &str, flat: bool) -> (bool, bool) {
    let b = p.as_bytes();
    let get = |i: usize| b.get(i).copied().unwrap_or(0);
    let (mut i, mut nested) = (0, false);
    // One entry per open class: whether its first member is still to come.
    let mut classes: Vec<bool> = vec![];
    let (mut x, mut xs) = (false, vec![]);
    while i < b.len() {
        let c = b[i];
        if let Some(first) = classes.last_mut() {
            let was_first = std::mem::replace(first, false);
            if c == b'\\' && i + 1 < b.len() {
                if matches!(b[i + 1], b'Q' | b'E' | b'h' | b'H') {
                    return (true, nested);
                }
                i += 2;
            } else if c == b'[' && i + 1 < b.len() {
                let k = b[i + 1];
                if matches!(k, b':' | b'.' | b'=')
                    && let Some(n) = b[i + 2..].windows(2).position(|w| w == [k, b']'])
                {
                    i += n + 4;
                    continue;
                }
                i += 1;
                if !flat {
                    nested = true;
                    i += usize::from(get(i) == b'^');
                    classes.push(true);
                }
            } else {
                if c == b']' && !was_first {
                    classes.pop();
                }
                i += 1;
            }
            continue;
        }
        match c {
            b'#' if x => {
                i = memchr::memchr(b'\n', &b[i..]).map_or(b.len(), |n| i + n + 1);
            }
            b'\\' => {
                let (n, d) = (get(i + 1), get(i + 2));
                let quoted = matches!(d, b'<' | b'\'' | b'{');
                if matches!(n, b'1'..=b'9')
                    || b"KZQEhHRXG".contains(&n)
                    || (n == b'k' && quoted)
                    || (n == b'g' && (quoted || d.is_ascii_digit() || matches!(d, b'+' | b'-')))
                {
                    return (true, nested);
                }
                i += 2;
            }
            b'{' if !rust_bound(&b[i..]) => return (true, nested),
            b'[' => {
                i += 1;
                i += usize::from(get(i) == b'^');
                classes.push(true);
            }
            b'(' => {
                if get(i + 1) == b'?' {
                    let (k, n) = (get(i + 2), get(i + 3));
                    if matches!(k, b'=' | b'!' | b'>' | b'|')
                        || (k == b'<' && matches!(n, b'=' | b'!'))
                        || (k == b'P' && n == b'=')
                    {
                        return (true, nested);
                    }
                    if k == b'#' {
                        i += 3;
                        while i < b.len() && b[i] != b')' {
                            i += if b[i] == b'\\' { 2 } else { 1 };
                        }
                        i += 1;
                        continue;
                    }
                    let body = &b[i + 2..];
                    let n = body.iter().take_while(|c| b"-xRimsUu".contains(c)).count();
                    let end = body.get(n).copied();
                    if n > 0 && matches!(end, Some(b':' | b')')) {
                        let neg = memchr::memchr(b'-', &body[..n]).unwrap_or(n);
                        let on = memchr::memchr(b'x', &body[..n]).map(|p| p < neg);
                        if end == Some(b':') {
                            xs.push(x);
                        }
                        x = on.unwrap_or(x);
                        i += 2 + n + 1;
                        continue;
                    }
                }
                xs.push(x);
                i += 1;
            }
            b')' => {
                x = xs.pop().unwrap_or(x);
                i += 1;
                if possessive_after(&b[i..]) {
                    return (true, nested);
                }
            }
            _ => i += 1,
        }
    }
    (false, nested && !classes.is_empty())
}

fn possessive_after(b: &[u8]) -> bool {
    match b.first() {
        Some(b'*' | b'+' | b'?') => b.get(1) == Some(&b'+'),
        Some(b'{') if rust_bound(b) => {
            memchr::memchr(b'}', b).is_some_and(|n| b.get(n + 1) == Some(&b'+'))
        }
        _ => false,
    }
}

// ---- engines

/// Lowers to regex-syntax. `None` when only the backtracker can run the pattern.
fn lower(p: &Part) -> Option<Hir> {
    let all = |v: &[Part]| v.iter().map(lower).collect::<Option<Vec<_>>>();
    Some(match p {
        Part::Nothing => Hir::empty(),
        Part::Sym(c) => Hir::class(Class::Unicode((**c).clone())),
        Part::At(a) => Hir::look(match a {
            At::Start => Look::Start,
            // Exact for text without a final newline, the only text this is used on.
            At::End | At::EndNl => Look::End,
            At::LineStart => Look::StartLF,
            At::LineEnd => Look::EndLF,
            At::Search => return None,
        }),
        Part::Word(k, unicode) => Hir::look(match (k, unicode) {
            (Word::Boundary, true) => Look::WordUnicode,
            (Word::Boundary, false) => Look::WordAscii,
            (Word::Inside, true) => Look::WordUnicodeNegate,
            (Word::Inside, false) => Look::WordAsciiNegate,
            (Word::Start, true) => Look::WordStartUnicode,
            (Word::Start, false) => Look::WordStartAscii,
            (Word::End, true) => Look::WordEndUnicode,
            (Word::End, false) => Look::WordEndAscii,
            (Word::StartHalf, true) => Look::WordStartHalfUnicode,
            (Word::StartHalf, false) => Look::WordStartHalfAscii,
            (Word::EndHalf, true) => Look::WordEndHalfUnicode,
            (Word::EndHalf, false) => Look::WordEndHalfAscii,
        }),
        Part::Group(i, b) => Hir::capture(hir::Capture {
            index: *i,
            name: None,
            sub: Box::new(lower(b)?),
        }),
        Part::Seq(v) => Hir::concat(all(v)?),
        Part::Alt(v) => Hir::alternation(all(v)?),
        Part::Repeat {
            body,
            min,
            max,
            lazy,
            possessive: false,
        } => Hir::repetition(hir::Repetition {
            min: *min,
            max: *max,
            greedy: !lazy,
            sub: Box::new(lower(body)?),
        }),
        _ => return None,
    })
}

fn automaton(h: &Hir, kind: MatchKind) -> P<meta::Regex> {
    let config = meta::Config::new()
        .match_kind(kind)
        .nfa_size_limit(Some(64 << 20))
        .hybrid_cache_capacity(8 << 20);
    let r = meta::Builder::new().configure(config).build_from_hir(h);
    r.map_err(|_| "the pattern is too large".into())
}

enum Op {
    Char(Set),
    At(At),
    Word(Word, bool),
    Split(usize, usize),
    Jump(usize),
    Open(usize),
    Close(usize),
    /// Records where a loop's iteration starts.
    Enter(usize),
    /// Leaves the loop for the second target when the iteration consumed nothing.
    Again(usize, usize),
    Atomic(usize),
    Look {
        entry: usize,
        ahead: bool,
        positive: bool,
        widths: (usize, usize),
    },
    Backref(usize, bool),
    Reset,
    Grapheme,
    /// Ends the pattern or a sub-pattern.
    Match,
}

struct Prog {
    ops: Vec<Op>,
    loops: usize,
    groups: usize,
    widths: HashMap<u32, Width>,
}

type Width = Option<(usize, usize)>;

/// Computes the fewest and most characters a part matches, for lookbehind.
#[derive(Default)]
struct Widths<'a> {
    bodies: HashMap<u32, &'a Part>,
    /// Finished groups; a group being measured is absent or `None`, so a reference to itself
    /// has no bound.
    done: HashMap<u32, Width>,
}

impl<'a> Widths<'a> {
    fn groups(root: &'a Part) -> HashMap<u32, Width> {
        let mut w = Widths::default();
        w.collect(root);
        for i in w.bodies.keys().copied().collect::<Vec<_>>() {
            w.group(i);
        }
        w.done
    }

    fn collect(&mut self, p: &'a Part) {
        match p {
            Part::Group(i, b) => {
                self.bodies.insert(*i, b);
                self.collect(b);
            }
            Part::Atomic(b) | Part::Look { body: b, .. } | Part::Repeat { body: b, .. } => {
                self.collect(b);
            }
            Part::Seq(v) | Part::Alt(v) => v.iter().for_each(|p| self.collect(p)),
            _ => {}
        }
    }

    fn group(&mut self, i: u32) -> Width {
        if let Some(w) = self.done.get(&i) {
            return *w;
        }
        self.done.insert(i, None);
        let body = *self.bodies.get(&i)?;
        let w = self.of(body);
        self.done.insert(i, w);
        w
    }

    fn of(&mut self, p: &'a Part) -> Width {
        Some(match p {
            Part::Sym(_) => (1, 1),
            Part::Group(i, _) => self.group(*i)?,
            // A reference matches nothing while its group is unset.
            Part::Backref(i, _) => (0, self.group(*i)?.1),
            Part::Atomic(b) => self.of(b)?,
            Part::Seq(v) => {
                let mut w = (0, 0);
                for p in v {
                    let x = self.of(p)?;
                    w = (w.0 + x.0, w.1 + x.1);
                }
                w
            }
            Part::Alt(v) => {
                let mut w = (usize::MAX, 0);
                for p in v {
                    let x = self.of(p)?;
                    w = (w.0.min(x.0), w.1.max(x.1));
                }
                w
            }
            Part::Repeat { body, min, max, .. } => {
                let x = self.of(body)?;
                let max = if x.1 == 0 { 0 } else { (*max)? as usize };
                (x.0 * *min as usize, x.1.checked_mul(max)?)
            }
            Part::Grapheme => return None,
            _ => (0, 0),
        })
    }
}

impl Prog {
    fn push(&mut self, op: Op) -> P<usize> {
        if self.ops.len() >= MAX_OPS {
            return no("pattern exceeds the 32768 instruction budget");
        }
        self.ops.push(op);
        Ok(self.ops.len() - 1)
    }

    /// A sub-pattern that runs on its own and ends in `Match`; returns its entry.
    fn sub(&mut self, p: &Part) -> P<usize> {
        let jump = self.push(Op::Jump(0))?;
        self.emit(p)?;
        self.push(Op::Match)?;
        self.ops[jump] = Op::Jump(self.ops.len());
        Ok(jump + 1)
    }

    fn split(&mut self, at: usize, body: usize, exit: usize, lazy: bool) {
        self.ops[at] = if lazy {
            Op::Split(exit, body)
        } else {
            Op::Split(body, exit)
        };
    }

    fn emit(&mut self, p: &Part) -> P<()> {
        match p {
            Part::Nothing => {}
            Part::Sym(c) => {
                self.push(Op::Char(c.clone()))?;
            }
            Part::At(a) => {
                self.push(Op::At(*a))?;
            }
            Part::Word(k, u) => {
                self.push(Op::Word(*k, *u))?;
            }
            Part::Group(i, b) => {
                self.push(Op::Open(*i as usize))?;
                self.emit(b)?;
                self.push(Op::Close(*i as usize))?;
            }
            Part::Seq(v) => v.iter().try_for_each(|p| self.emit(p))?,
            Part::Alt(v) => {
                let mut ends = vec![];
                for (i, p) in v.iter().enumerate() {
                    if i + 1 == v.len() {
                        self.emit(p)?;
                        break;
                    }
                    let at = self.push(Op::Jump(0))?;
                    self.emit(p)?;
                    ends.push(self.push(Op::Jump(0))?);
                    self.ops[at] = Op::Split(at + 1, self.ops.len());
                }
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
                if *possessive {
                    let plain = Part::Repeat {
                        body: body.clone(),
                        min: *min,
                        max: *max,
                        lazy: false,
                        possessive: false,
                    };
                    return self.emit(&Part::Atomic(Box::new(plain)));
                }
                for _ in 0..*min {
                    self.emit(body)?;
                }
                let Some(max) = max else {
                    let slot = self.loops;
                    self.loops += 1;
                    let at = self.push(Op::Jump(0))?;
                    self.push(Op::Enter(slot))?;
                    self.emit(body)?;
                    let again = self.push(Op::Jump(0))?;
                    self.push(Op::Jump(at))?;
                    let exit = self.ops.len();
                    self.ops[again] = Op::Again(slot, exit);
                    self.split(at, at + 1, exit, *lazy);
                    return Ok(());
                };
                let mut splits = vec![];
                for _ in *min..*max {
                    splits.push(self.push(Op::Jump(0))?);
                    self.emit(body)?;
                }
                for at in splits {
                    self.split(at, at + 1, self.ops.len(), *lazy);
                }
            }
            Part::Atomic(b) => {
                let entry = self.sub(b)?;
                self.push(Op::Atomic(entry))?;
            }
            Part::Look {
                ahead,
                positive,
                body,
            } => {
                let mut widths = (0, 0);
                if !ahead {
                    let mut all = Widths {
                        bodies: HashMap::new(),
                        done: std::mem::take(&mut self.widths),
                    };
                    let w = all.of(body).filter(|w| w.1 <= MAX_LOOKBEHIND);
                    self.widths = all.done;
                    widths =
                        w.ok_or("lookbehind must have a bounded width of at most 256 scalars")?;
                }
                let entry = self.sub(body)?;
                self.push(Op::Look {
                    entry,
                    ahead: *ahead,
                    positive: *positive,
                    widths,
                })?;
            }
            Part::Backref(i, icase) => {
                self.push(Op::Backref(*i as usize, *icase))?;
            }
            Part::Reset => {
                self.push(Op::Reset)?;
            }
            Part::Grapheme => {
                self.push(Op::Grapheme)?;
            }
        }
        Ok(())
    }
}

/// An undo record: a choice to resume, or a slot to restore.
enum Undo {
    Try(usize, usize),
    Cap(usize, Option<Span>),
    Open(usize, usize),
    Loop(usize, usize),
    Start(usize),
}

struct Vm<'a> {
    p: &'a Prog,
    s: &'a str,
    search: usize,
    start: usize,
    caps: Caps,
    open: Vec<usize>,
    loops: Vec<usize>,
    undo: Vec<Undo>,
    steps: usize,
}

fn is_word(c: Option<char>, unicode: bool) -> bool {
    c.is_some_and(|c| {
        if unicode {
            regex_syntax::is_word_character(c)
        } else {
            c == '_' || c.is_ascii_alphanumeric()
        }
    })
}

fn same_fold(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || a.to_uppercase().eq(b.to_uppercase())
}

impl Vm<'_> {
    fn holds(&self, a: At, i: usize) -> bool {
        let b = self.s.as_bytes();
        match a {
            At::Start => i == 0,
            At::End => i == b.len(),
            At::EndNl => i == b.len() || (i + 1 == b.len() && b[i] == b'\n'),
            At::LineStart => i == 0 || b[i - 1] == b'\n',
            At::LineEnd => i == b.len() || b[i] == b'\n',
            At::Search => i == self.search,
        }
    }

    fn word(&self, k: Word, unicode: bool, i: usize) -> bool {
        let before = is_word(self.s[..i].chars().next_back(), unicode);
        let after = is_word(self.s[i..].chars().next(), unicode);
        match k {
            Word::Boundary => before != after,
            Word::Inside => before == after,
            Word::Start => !before && after,
            Word::End => before && !after,
            Word::StartHalf => !before,
            Word::EndHalf => !after,
        }
    }

    fn backref(&self, g: usize, icase: bool, i: usize) -> Option<usize> {
        let (lo, hi) = self.caps[g]?;
        let want = &self.s[lo..hi];
        let rest = &self.s[i..];
        if !icase {
            return rest.starts_with(want).then_some(i + want.len());
        }
        let mut it = rest.chars();
        let ok = want
            .chars()
            .all(|c| it.next().is_some_and(|d| same_fold(c, d)));
        ok.then(|| self.s.len() - it.as_str().len())
    }

    /// Backs out to an earlier depth without resuming its choices, restoring slots if asked.
    fn cut(&mut self, base: usize, restore: bool) {
        if restore {
            while self.undo.len() > base {
                self.restore_one();
            }
        } else {
            // Keep the restores: an outer choice may still need them.
            let mut kept = self.undo.split_off(base);
            kept.retain(|u| !matches!(u, Undo::Try(..)));
            self.undo.append(&mut kept);
        }
    }

    /// Undoes the last record; a choice yields its state.
    fn restore_one(&mut self) -> Option<(usize, usize)> {
        match self.undo.pop()? {
            Undo::Try(pc, i) => return Some((pc, i)),
            Undo::Cap(g, v) => self.caps[g] = v,
            Undo::Open(g, v) => self.open[g] = v,
            Undo::Loop(g, v) => self.loops[g] = v,
            Undo::Start(v) => self.start = v,
        }
        None
    }

    /// Runs from `pc` to a `Match`, where `end` accepts the position.
    fn run(&mut self, pc: usize, i: usize, end: Option<usize>) -> Option<usize> {
        let base = self.undo.len();
        let (mut pc, mut i) = (pc, i);
        loop {
            self.steps += 1;
            if self.steps > STEPS {
                return None;
            }
            let next = match &self.p.ops[pc] {
                Op::Char(c) => {
                    let ch = self.s[i..].chars().next().filter(|ch| {
                        let r = c.ranges();
                        let k = r.partition_point(|r| r.end() < *ch);
                        r.get(k).is_some_and(|r| r.start() <= *ch)
                    });
                    ch.map(|ch| (pc + 1, i + ch.len_utf8()))
                }
                Op::At(a) => self.holds(*a, i).then_some((pc + 1, i)),
                Op::Word(k, u) => self.word(*k, *u, i).then_some((pc + 1, i)),
                Op::Split(a, b) => {
                    self.undo.push(Undo::Try(*b, i));
                    Some((*a, i))
                }
                Op::Jump(a) => Some((*a, i)),
                Op::Open(g) => {
                    self.undo.push(Undo::Open(*g, self.open[*g]));
                    self.open[*g] = i;
                    Some((pc + 1, i))
                }
                Op::Close(g) => {
                    self.undo.push(Undo::Cap(*g, self.caps[*g]));
                    self.caps[*g] = Some((self.open[*g], i));
                    Some((pc + 1, i))
                }
                Op::Enter(l) => {
                    self.undo.push(Undo::Loop(*l, self.loops[*l]));
                    self.loops[*l] = i;
                    Some((pc + 1, i))
                }
                Op::Again(l, exit) => Some((if self.loops[*l] == i { *exit } else { pc + 1 }, i)),
                Op::Atomic(entry) => {
                    let depth = self.undo.len();
                    let r = self.run(*entry, i, None);
                    if r.is_some() {
                        self.cut(depth, false);
                    }
                    r.map(|i| (pc + 1, i))
                }
                Op::Look {
                    entry,
                    ahead,
                    positive,
                    widths,
                } => {
                    let depth = self.undo.len();
                    let hit = if *ahead {
                        self.run(*entry, i, None).is_some()
                    } else {
                        self.behind(*entry, *widths, i)
                    };
                    self.cut(depth, !(hit && *positive));
                    (hit == *positive).then_some((pc + 1, i))
                }
                Op::Backref(g, icase) => self.backref(*g, *icase, i).map(|i| (pc + 1, i)),
                Op::Reset => {
                    self.undo.push(Undo::Start(self.start));
                    self.start = i;
                    Some((pc + 1, i))
                }
                Op::Grapheme => {
                    let g = self.s[i..].graphemes(true).next();
                    g.map(|g| (pc + 1, i + g.len()))
                }
                Op::Match => {
                    if end.is_none_or(|e| e == i) {
                        return Some(i);
                    }
                    None
                }
            };
            if let Some(n) = next {
                (pc, i) = n;
                continue;
            }
            loop {
                if self.undo.len() <= base {
                    return None;
                }
                if let Some(n) = self.restore_one() {
                    (pc, i) = n;
                    break;
                }
            }
        }
    }

    fn behind(&mut self, entry: usize, (min, max): (usize, usize), i: usize) -> bool {
        let mut from = i;
        for n in 0..=max {
            if n >= min && self.run(entry, from, Some(i)).is_some() {
                return true;
            }
            match self.s[..from].chars().next_back() {
                Some(c) => from -= c.len_utf8(),
                None => return false,
            }
        }
        false
    }
}

/// How to find the longest match from a fixed start, for the `l` flag.
enum Longest {
    No,
    Automaton(meta::Regex),
    /// Possessive repeats need the backtracker: try each end, longest first.
    Search,
}

pub struct Regex {
    fast: Option<meta::Regex>,
    longest: Longest,
    /// Blood does not widen `\B` matches in text that is not ASCII.
    ascii_longest: bool,
    prog: Option<Prog>,
    /// The automaton is only exact for text without a final newline.
    nl_sensitive: bool,
    /// The automaton's groups can be trusted.
    fast_groups: bool,
    pub names: Vec<String>,
}

fn any(p: &Part, f: &dyn Fn(&Part) -> bool) -> bool {
    f(p) || match p {
        Part::Group(_, b) | Part::Atomic(b) | Part::Look { body: b, .. } => any(b, f),
        Part::Repeat { body, .. } => any(body, f),
        Part::Seq(v) | Part::Alt(v) => v.iter().any(|p| any(p, f)),
        _ => false,
    }
}

/// Whether every match starts at the only `^`.
fn front(p: &Part) -> bool {
    let start = |p: &Part| matches!(p, Part::At(At::Start));
    match p {
        Part::Group(_, b) => front(b),
        Part::Alt(v) => v.iter().all(front),
        Part::Seq(v) => front(&v[0]) && !v[1..].iter().any(|p| any(p, &start)),
        p => start(p),
    }
}

/// Blood prefers the longest match only for patterns that its table automaton runs; lazy
/// repeats, line anchors, and an inner `^` keep the leftmost-first match.
fn widens(p: &Part) -> bool {
    let plain = |p: &Part| {
        matches!(
            p,
            Part::At(At::LineStart | At::LineEnd) | Part::Repeat { lazy: true, .. }
        )
    };
    let start = |p: &Part| matches!(p, Part::At(At::Start));
    !any(p, &plain) && (front(p) || !any(p, &start))
}

fn resolve(p: &mut Part, ids: &[u32]) {
    match p {
        Part::Backref(i, _) => {
            let k = (u32::MAX - *i) as usize;
            if let Some(id) = ids.get(k) {
                *i = *id;
            }
        }
        Part::Group(_, b) | Part::Atomic(b) | Part::Look { body: b, .. } => resolve(b, ids),
        Part::Repeat { body, .. } => resolve(body, ids),
        Part::Seq(v) | Part::Alt(v) => v.iter_mut().for_each(|p| resolve(p, ids)),
        _ => {}
    }
}

impl Regex {
    pub fn new(pattern: &str, longest: bool) -> P<Regex> {
        let pcre = needs_pcre(pattern);
        if !pcre && pattern.len() > MAX_BYTES {
            return Err(format!("a pattern may be at most {MAX_BYTES} bytes"));
        }
        let mut p = Parser {
            b: pattern.as_bytes(),
            s: pattern,
            i: 0,
            pcre,
            f: Flags {
                icase: false,
                unicode: true,
                dotall: false,
                multiline: false,
                extended: false,
                swap: false,
                crlf: false,
            },
            nest: 0,
            in_look: false,
            names: vec![],
            count: 0,
            reset: false,
            by_name: HashMap::new(),
            refs: vec![],
            max_ref: 0,
        };
        let mut root = p.alternatives(false)?;
        if p.i < pattern.len() {
            return no("an unmatched `)`");
        }
        if p.max_ref as usize > p.names.len() {
            return no("backreference to non-existent capture group");
        }
        let mut ids = vec![];
        for (_, name) in &p.refs {
            let id = p.by_name.get(name);
            ids.push(*id.ok_or("backreference to unknown capture group name")?);
        }
        resolve(&mut root, &ids);
        // Two groups may share a number after `(?|...)`, which the automaton cannot express.
        let hir = lower(&root).filter(|_| !p.reset);
        let fast = hir.as_ref().map(|h| automaton(h, MatchKind::LeftmostFirst));
        let fast = fast.transpose()?;
        let longest = match &hir {
            _ if !longest || pcre || !widens(&root) => Longest::No,
            Some(h) => Longest::Automaton(automaton(h, MatchKind::All)?),
            None => Longest::Search,
        };
        let inside = |p: &Part| matches!(p, Part::Word(Word::Inside, true));
        let prog = if pcre || fast.is_none() {
            let mut prog = Prog {
                ops: vec![],
                loops: 0,
                groups: p.names.len() + 1,
                widths: Widths::groups(&root),
            };
            prog.emit(&root)?;
            prog.push(Op::Match)?;
            Some(prog)
        } else {
            None
        };
        // The engines can disagree on the groups inside an empty or repeated iteration.
        let looped = |p: &Part| {
            let group = |p: &Part| matches!(p, Part::Group(..));
            matches!(p, Part::Repeat { body, .. } if any(body, &group))
        };
        Ok(Regex {
            fast,
            longest,
            ascii_longest: any(&root, &inside),
            nl_sensitive: any(&root, &|p| matches!(p, Part::At(At::EndNl))),
            fast_groups: !pcre || !any(&root, &looped),
            prog,
            names: p.names,
        })
    }

    fn fast_for(&self, s: &str) -> Option<&meta::Regex> {
        let exact = !self.nl_sensitive || !s.ends_with('\n');
        self.fast.as_ref().filter(|_| exact)
    }

    pub fn is_match(&self, s: &str) -> bool {
        match self.fast_for(s) {
            Some(r) => r.is_match(s),
            None => self.captures_at(s, 0).is_some(),
        }
    }

    fn vm<'a>(&self, p: &'a Prog, s: &'a str, search: usize) -> Vm<'a> {
        Vm {
            p,
            s,
            search,
            start: 0,
            caps: vec![None; p.groups],
            open: vec![0; p.groups],
            loops: vec![usize::MAX; p.loops],
            undo: vec![],
            steps: 0,
        }
    }

    /// The leftmost match at or after `at`, which sees the text before it.
    pub fn captures_at(&self, s: &str, at: usize) -> Option<Caps> {
        let mut from = at;
        if let Some(r) = self.fast_for(s) {
            let input = Input::new(s).range(at..);
            if self.fast_groups {
                if self.names.is_empty() {
                    let m = r.search(&input)?;
                    return Some(vec![Some((m.start(), m.end()))]);
                }
                let mut c = r.create_captures();
                r.search_captures(&input, &mut c);
                c.get_match()?;
                let groups = 0..=self.names.len();
                let span = |i| c.get_group(i).map(|g| (g.start, g.end));
                return Some(groups.map(span).collect());
            }
            from = r.search(&input)?.start();
        }
        let p = self.prog.as_ref()?;
        let mut vm = self.vm(p, s, at);
        let mut total = 0;
        loop {
            vm.start = from;
            vm.steps = 0;
            if let Some(end) = vm.run(0, from, None) {
                // `\K` can move the start past the end.
                vm.caps[0] = Some((vm.start, end));
                return Some(vm.caps);
            }
            total += vm.steps;
            if vm.steps > STEPS || total > STEPS * 4 + s.len() * 64 {
                return None;
            }
            from += s[from..].chars().next()?.len_utf8();
            vm.undo.clear();
            vm.caps.fill(None);
        }
    }

    /// The end of the longest match that starts at `at`, where a match is known to start.
    pub fn longest_at(&self, s: &str, at: usize) -> Option<usize> {
        if self.ascii_longest && !s.is_ascii() {
            return None;
        }
        match &self.longest {
            Longest::No => None,
            Longest::Automaton(r) => {
                let input = Input::new(s).range(at..).anchored(Anchored::Yes);
                Some(r.search(&input)?.end())
            }
            Longest::Search => {
                let mut vm = self.vm(self.prog.as_ref()?, s, at);
                let ends = s[at..].char_indices().map(|(i, _)| at + i).rev();
                std::iter::once(s.len())
                    .chain(ends)
                    .find(|e| vm.run(0, at, Some(*e)).is_some())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(p: &str, s: &str) -> Option<Caps> {
        Regex::new(p, false).unwrap().captures_at(s, 0)
    }

    #[test]
    fn backtracker_handles_what_the_automaton_cannot() {
        assert_eq!(spans(r"(a+)\1", "aaaa").unwrap()[0], Some((0, 4)));
        assert_eq!(spans(r"(?<=é)b", "aéb").unwrap()[0], Some((3, 4)));
        assert_eq!(spans(r"(?!ab)a.", "abac").unwrap()[0], Some((2, 4)));
        assert_eq!(spans(r"b\Z", "ab\n").unwrap()[0], Some((1, 2)));
        assert_eq!(spans(r"(?>a+)ab", "aaab"), None);
        assert_eq!(spans(r"(?:a*)*\Z", "aaa").unwrap()[0], Some((0, 3)));
        assert_eq!(spans(r"(?=(a))\1b\Z", "ab").unwrap()[1], Some((0, 1)));
    }

    #[test]
    fn catastrophic_patterns_give_up() {
        assert_eq!(spans(r"(a+)+\1b", &"a".repeat(40)), None);
    }

    #[test]
    fn engines_agree_on_end_anchors() {
        for s in ["", "a", "a\n", "a\n\n", "ba", "b\na"] {
            let r = Regex::new(r"a?\Z", false).unwrap();
            let slow = Regex::new(r"a?(?=\n?\z)", false).unwrap();
            assert_eq!(r.captures_at(s, 0), slow.captures_at(s, 0), "{s:?}");
        }
    }
}
