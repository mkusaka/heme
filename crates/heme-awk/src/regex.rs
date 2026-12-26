//! POSIX ERE matching with AWK extensions and leftmost-longest spans.
//!
//! A pattern is translated to the syntax of `heme-regex`, which matches it with a DFA or, if
//! that would be too large, with its Pike VM. Patterns that are just literals, byte sets or
//! anchored text get engines of their own.
//!
//! In UTF-8 mode an ill-formed byte is a character of its own: `.` and negated sets match
//! it, `\xHH` names it, and it belongs to no class. The parser represents byte `b` as the
//! code point `0xdc00 + b`, which no text contains otherwise.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use heme_regex::{
    BudgetMode, ByteSet, CompileOptions, Matcher, Parsed, Refused, Scratch, Span, Teddy,
    parse_runtime_bytes, parse_runtime_lossy,
};
use memchr::memmem;

use crate::lru::{self, Lru};
use crate::prefilter::{self, Prefilter};
use crate::scan::same;
use crate::utf;

/// Code points of ill-formed bytes.
#[cfg(test)]
#[path = "tests/regex_ere.rs"]
mod ported;

const RAW_CP: u32 = 0xdc00;
/// A code point no text contains.
const NO_MATCH: u32 = 0x11_ffff;
const DUP_MAX: u32 = 255;
const DEPTH_LIMIT: u32 = 32;
/// Limits on the patterns kept: their number, and their estimated size together.
const MAX_ARMS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Invalid(String),
    TooDeep,
    TooBig,
}

type Res<T> = Result<T, Error>;

fn invalid<T>(msg: &str) -> Res<T> {
    Err(Error::Invalid(msg.into()))
}

fn refused(r: &Refused) -> Error {
    let has = |s: &str| r.why.contains(s);
    if has("too deep") {
        Error::TooDeep
    } else if ["budget", "at most", "too big", "too many", "states"]
        .iter()
        .any(|s| has(s))
    {
        Error::TooBig
    } else {
        Error::Invalid(r.why.clone())
    }
}

enum Engine {
    Empty,
    Literal(Box<memmem::Finder<'static>>),
    /// Any of several literals.
    Literals(Box<Teddy>),
    /// `^text`, with a byte of a set after it if there is one.
    Prefix(Box<[u8]>, Option<Box<ByteSet>>),
    /// `text$`
    Suffix(Box<[u8]>),
    /// `^text$`
    Exact(Box<[u8]>),
    /// One byte of a set, or a run of them. In UTF-8 mode the set is ASCII only.
    Set(Box<ByteSet>, bool),
    /// One byte of a set, then any number of bytes of another.
    SetRun(Box<[ByteSet; 2]>),
    General(Box<General>),
}

struct General {
    /// Text without which there is no match.
    needs: Option<memmem::Finder<'static>>,
    matcher: Matcher,
    /// For ASCII text in a byte locale, when the first one has no DFA.
    ascii: Option<Matcher>,
    scratch: RefCell<Scratch>,
    spans: RefCell<Vec<Span>>,
}

impl General {
    fn pick(&self, text: &[u8]) -> &Matcher {
        match &self.ascii {
            Some(m) if text.is_ascii() => m,
            _ => &self.matcher,
        }
    }

    fn lacks(&self, text: &[u8]) -> bool {
        self.needs.as_ref().is_some_and(|f| f.find(text).is_none())
    }
}

pub struct Regex {
    engine: Engine,
    utf8: bool,
    /// Estimated size, which counts against `lru::MAX_BYTES`.
    pub bytes: usize,
}

/// Whether `text` begins with `s` and then a byte of `set`, if there is one.
fn starts(text: &[u8], s: &[u8], set: Option<&ByteSet>) -> bool {
    text.len() >= s.len()
        && same(&text[..s.len()], s)
        && set.is_none_or(|t| text.get(s.len()).is_some_and(|b| t.contains(*b)))
}

fn options() -> CompileOptions {
    CompileOptions {
        budget: BudgetMode::Runtime,
        longest: true,
        ..CompileOptions::default()
    }
}

fn parse(translated: &str, utf8: bool) -> Res<Parsed> {
    if utf8 {
        parse_runtime_lossy(translated)
    } else {
        parse_runtime_bytes(translated)
    }
    .map_err(|r| refused(&r))
}

/// Compiles a byte-mode pattern without bytes above 0x7f or named classes for ASCII text.
fn ascii_matcher(translated: &str) -> Option<Matcher> {
    let body = translated.strip_prefix("(?s-u)")?;
    let b = body.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            (0x80.., _) | (b'[', Some(b':')) => return None,
            (b'\\', Some(b'n')) => i += 2,
            (b'\\', Some(b'x')) if b.get(i + 2).is_some_and(|h| (b'0'..=b'7').contains(h)) => {
                i += 4
            }
            (b'\\', _) => return None,
            _ => i += 1,
        }
    }
    let parsed = parse_runtime_lossy(&format!("(?s){body}")).ok()?;
    let m = Matcher::from_parsed(&parsed, options()).ok()?;
    (!m.uses_pike()).then_some(m)
}

impl Regex {
    /// Compiles `pat`. `paragraph` also accepts a newline as a match, for field splitting
    /// when `RS` is empty.
    pub fn new(pat: &[u8], utf8: bool, posix: bool, paragraph: bool) -> Res<Regex> {
        let translated = translate(pat, utf8, posix, paragraph)?;
        let base = pat.len() + translated.len() + 128;
        let done = |engine, extra| {
            Ok(Regex {
                engine,
                utf8,
                bytes: base + extra,
            })
        };
        if !paragraph && pat.is_empty() {
            return done(Engine::Empty, 0);
        }
        if let Some((e, extra)) = simple_engine(pat, utf8, paragraph) {
            return done(e, extra);
        }
        let parsed = parse(&translated, utf8)?;
        let needs = match &parsed.info().required_literals[..] {
            [l] if !l.fold && l.text.len() >= 2 => {
                Some(memmem::Finder::new(l.text.as_bytes()).into_owned())
            }
            _ => None,
        };
        let matcher = Matcher::from_parsed(&parsed, options()).map_err(|r| refused(&r))?;
        let ascii = if !utf8 && matcher.uses_pike() {
            ascii_matcher(&translated)
        } else {
            None
        };
        let size = |m: &Matcher, base, per| {
            if m.has_flat_dfa() {
                4096 + translated.len() * 16
            } else {
                base + translated.len() * per
            }
        };
        let extra = size(&matcher, 1024, 8) + ascii.as_ref().map_or(0, |m| size(m, 1024, 0));
        done(
            Engine::General(Box::new(General {
                needs,
                matcher,
                ascii,
                scratch: RefCell::new(Scratch::new()),
                spans: RefCell::default(),
            })),
            extra,
        )
    }

    /// Leftmost-longest match starting at or after `from`. `^` matches only at offset 0.
    pub fn find_at(&self, text: &[u8], from: usize) -> Option<Range<usize>> {
        match &self.engine {
            Engine::Empty => Some(from..from),
            Engine::Literal(f) => {
                let lo = from + f.find(&text[from..])?;
                Some(lo..lo + f.needle().len())
            }
            Engine::Literals(t) => t.find_longest_at(text, from).map(|m| m.lo..m.hi),
            Engine::Prefix(s, set) => {
                let n = s.len() + usize::from(set.is_some());
                (from == 0 && starts(text, s, set.as_deref())).then_some(0..n)
            }
            Engine::Suffix(s) => {
                let lo = text.len().checked_sub(s.len())?;
                (lo >= from && text[lo..] == **s).then_some(lo..text.len())
            }
            Engine::Exact(s) => (from == 0 && *text == **s).then_some(0..s.len()),
            Engine::Set(set, plus) => {
                let lo = set.find_first(text, from)?;
                let hi = if *plus {
                    set.find_first_not(text, lo + 1).unwrap_or(text.len())
                } else {
                    lo + 1
                };
                Some(lo..hi)
            }
            Engine::SetRun(sets) => {
                let lo = sets[0].find_first(text, from)?;
                Some(lo..sets[1].find_first_not(text, lo + 1).unwrap_or(text.len()))
            }
            Engine::General(g) => {
                if g.lacks(&text[from..]) {
                    return None;
                }
                let m = g.pick(text);
                m.find_bytes_at_scratch(text, from, &mut g.scratch.borrow_mut())
                    .map(|m| m.lo..m.hi)
            }
        }
    }

    /// Finds all matches in one pass and calls `f` for those that are not empty. Returns
    /// false, having done nothing, if this pattern has no faster way than single searches.
    pub fn each_match(&self, text: &[u8], f: &mut impl FnMut(usize, usize)) -> bool {
        let Engine::General(g) = &self.engine else {
            return false;
        };
        let m = g.pick(text);
        if m.uses_pike() {
            return false;
        }
        if g.lacks(text) {
            return true;
        }
        let mut spans = g.spans.borrow_mut();
        spans.clear();
        m.find_all_bytes_into_scratch(text, &mut g.scratch.borrow_mut(), &mut spans);
        spans
            .iter()
            .filter(|s| s.lo < s.hi)
            .for_each(|s| f(s.lo, s.hi));
        true
    }

    pub fn find(&self, text: &[u8]) -> Option<Range<usize>> {
        self.find_at(text, 0)
    }

    pub fn is_match(&self, text: &[u8]) -> bool {
        match &self.engine {
            Engine::Empty => true,
            Engine::Literal(f) => f.find(text).is_some(),
            Engine::Literals(t) => t.is_match(text),
            Engine::Prefix(s, set) => starts(text, s, set.as_deref()),
            Engine::Suffix(s) => text.ends_with(s),
            Engine::Exact(s) => *text == **s,
            Engine::Set(set, _) => set.find_first(text, 0).is_some(),
            Engine::SetRun(sets) => sets[0].find_first(text, 0).is_some(),
            Engine::General(g) => {
                !g.lacks(text)
                    && g.pick(text)
                        .is_match_bytes_at_scratch(text, 0, &mut g.scratch.borrow_mut())
            }
        }
    }

    /// The literal this pattern is, if it is one.
    pub fn as_literal(&self) -> Option<&memmem::Finder<'static>> {
        match &self.engine {
            Engine::Literal(f) => Some(f),
            _ => None,
        }
    }

    /// The single bytes this pattern matches, and whether it takes runs of them.
    pub fn as_set(&self) -> Option<(&ByteSet, bool)> {
        match &self.engine {
            Engine::Set(set, plus) => Some((set, *plus)),
            _ => None,
        }
    }

    pub fn char_step(&self, s: &[u8], at: usize) -> usize {
        utf::step(s, at, self.utf8)
    }
}

/// Patterns computed at run time, compiled once each.
pub struct Cache {
    utf8: bool,
    posix: bool,
    kept: Lru<(Vec<u8>, bool), Regex>,
    /// The most recent pattern: loops usually reuse one.
    last: Option<(Vec<u8>, bool, Rc<Regex>)>,
}

impl Cache {
    /// `fixed` is the size of the patterns in the program, which are never dropped.
    pub fn new(utf8: bool, posix: bool, fixed: usize) -> Cache {
        Cache {
            utf8,
            posix,
            kept: Lru::new(fixed),
            last: None,
        }
    }

    pub fn get(&mut self, pat: &[u8], paragraph: bool) -> Res<Rc<Regex>> {
        if let Some((p, para, re)) = &self.last
            && p == pat
            && *para == paragraph
        {
            return Ok(re.clone());
        }
        self.last = None;
        let key = (pat.to_vec(), paragraph);
        let re = match self.kept.get(&key) {
            Some(re) => re,
            None => {
                let re = Regex::new(pat, self.utf8, self.posix, paragraph)?;
                let cost = re.bytes;
                self.kept.insert(key, re, cost).ok_or(Error::TooBig)?
            }
        };
        self.last = Some((pat.to_vec(), paragraph, re.clone()));
        Ok(re)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.kept.len()
    }
}

const CLASSES: [(&str, &str); 12] = [
    ("alnum", r"\p{Alphabetic}\p{Nd}"),
    ("alpha", r"[\p{Alphabetic}\p{Nd}--0-9]"),
    (
        "blank",
        r"\x09 \u{1680}\u{2000}-\u{200a}\u{202f}\u{205f}\u{3000}",
    ),
    ("cntrl", r"\x00-\x1f\x7f-\u{9f}"),
    ("digit", "0-9"),
    (
        "graph",
        r"[\p{Assigned}--\x00-\x20\x7f-\u{9f}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}]",
    ),
    ("lower", r"\p{Lowercase}"),
    ("print", r"[\p{Assigned}--\x00-\x1f\x7f-\u{9f}]"),
    ("punct", r"\p{P}\p{S}"),
    (
        "space",
        r"\x09-\x0d \u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}",
    ),
    ("upper", r"\p{Uppercase}"),
    ("xdigit", "0-9A-Fa-f"),
];

/// Reads the escape whose letter is at `at` and returns the code point and the next offset.
fn read_escape(s: &[u8], at: usize, utf8: bool) -> Res<(u32, usize)> {
    let Some(&c) = s.get(at) else {
        return invalid("trailing backslash in regular expression");
    };
    let raw = |b: u32| if utf8 && b >= 0x80 { RAW_CP + b } else { b };
    let digit = |i: usize, radix| s.get(i).and_then(|b| (*b as char).to_digit(radix));
    let number = |start: usize, radix: u32, max: usize| {
        let (mut v, mut i) = (0u32, start);
        while let Some(d) = digit(i, radix).filter(|_| i < start + max) {
            v = v * radix + d;
            i += 1;
        }
        (v, i)
    };
    Ok(match c {
        b'a' => (7, at + 1),
        b'b' => (8, at + 1),
        b'f' => (12, at + 1),
        b'n' => (10, at + 1),
        b'r' => (13, at + 1),
        b't' => (9, at + 1),
        b'v' => (11, at + 1),
        b'0'..=b'7' => {
            let (v, i) = number(at, 8, 3);
            (raw(v & 0xff), i)
        }
        b'x' if digit(at + 1, 16).is_some() => {
            let (v, i) = number(at + 1, 16, 2);
            (raw(v), i)
        }
        b'u' if digit(at + 1, 16).is_some() => {
            let mut v = 0u32;
            let mut i = at + 1;
            while let Some(d) = digit(i, 16).filter(|_| i < at + 9) {
                v = v << 4 | d;
                i += 1;
            }
            (char::from_u32(v).map_or(NO_MATCH, u32::from), i)
        }
        _ => read_char(s, at, utf8),
    })
}

fn read_char(s: &[u8], at: usize, utf8: bool) -> (u32, usize) {
    let b = s[at];
    if b < 0x80 || !utf8 {
        return (u32::from(b), at + 1);
    }
    let n = utf::step(s, at, true);
    let cp = match std::str::from_utf8(&s[at..at + n]) {
        Ok(t) => t.chars().next().map_or(NO_MATCH, u32::from),
        Err(_) => RAW_CP + u32::from(b),
    };
    (cp, at + n)
}

fn read_unit(s: &[u8], at: usize, utf8: bool) -> Res<(u32, usize)> {
    if s[at] == b'\\' {
        read_escape(s, at + 1, utf8)
    } else {
        Ok(read_char(s, at, utf8))
    }
}

fn push_cp(out: &mut String, cp: u32) {
    match u8::try_from(cp) {
        Ok(b) if is_safe(b) => out.push(b as char),
        Ok(b) => out.push_str(&format!("\\x{b:02x}")),
        Err(_) => out.push_str(&format!("\\u{{{cp:x}}}")),
    }
}

/// Characters that mean themselves everywhere in a pattern.
fn is_safe(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b" :=,/_;!@#%<>".contains(&b)
}

const NOTHING: &str = "[a--a]";

struct Translator<'a> {
    s: &'a [u8],
    at: usize,
    utf8: bool,
    max_depth: u32,
    out: String,
    /// Offsets in `out` that need an extra `(?:`, one entry per group.
    opens: Vec<usize>,
}

#[derive(Default)]
struct Frame {
    start: usize,
    atoms: usize,
    alt: bool,
    depth: u32,
    anchor: bool,
    quant: bool,
    dollar: bool,
}

enum Interval {
    No,
    Yes(u32, Option<u32>, usize),
}

fn interval(s: &[u8], at: usize) -> Res<Interval> {
    let num = |mut i: usize| {
        let (start, mut v) = (i, 0u32);
        while let Some(d) = s.get(i).filter(|b| b.is_ascii_digit()) {
            v = (v * 10 + u32::from(d - b'0')).min(DUP_MAX + 1);
            i += 1;
        }
        (i > start).then_some((v, i))
    };
    let big = || invalid("repetition bound exceeds 255");
    let Some((min, i)) = num(at + 1) else {
        return Ok(Interval::No);
    };
    match s.get(i) {
        Some(b'}') if min > DUP_MAX => big(),
        Some(b'}') => Ok(Interval::Yes(min, Some(min), i + 1)),
        Some(b',') => match (s.get(i + 1), num(i + 1)) {
            (Some(b'}'), _) if min > DUP_MAX => big(),
            (Some(b'}'), _) => Ok(Interval::Yes(min, None, i + 2)),
            (_, Some((max, j))) if s.get(j) == Some(&b'}') => {
                if min > DUP_MAX || max > DUP_MAX {
                    big()
                } else if max < min {
                    invalid("repetition bound min exceeds max")
                } else {
                    Ok(Interval::Yes(min, Some(max), j + 1))
                }
            }
            _ => Ok(Interval::No),
        },
        _ => Ok(Interval::No),
    }
}

fn close_of(s: &[u8], from: usize, kind: u8) -> Option<usize> {
    memmem::find(s.get(from..)?, &[kind, b']']).map(|p| p + from)
}

fn is_named(s: &[u8], at: usize) -> Option<u8> {
    let k = *s.get(at + 1)?;
    (s[at] == b'[' && at + 2 < s.len() && matches!(k, b':' | b'.' | b'=')).then_some(k)
}

impl Translator<'_> {
    /// Applies the quantifiers after an atom that begins at `start` in the output.
    fn quantifiers(
        &mut self,
        start: usize,
        mut anchor: bool,
        mut quant: bool,
        mut depth: u32,
    ) -> Res<(bool, bool, u32)> {
        while let Some(&b) = self.s.get(self.at) {
            let (text, next) = match b {
                b'*' | b'+' | b'?' => ((b as char).to_string(), self.at + 1),
                b'{' => match interval(self.s, self.at)? {
                    Interval::No => break,
                    Interval::Yes(a, None, n) => (format!("{{{a},}}"), n),
                    Interval::Yes(a, Some(b), n) => (format!("{{{a},{b}}}"), n),
                },
                _ => break,
            };
            if quant || anchor {
                depth += 1;
                if depth >= self.max_depth {
                    return Err(Error::TooDeep);
                }
                self.opens.push(start);
                self.out.push(')');
                anchor = false;
            }
            self.out.push_str(&text);
            self.at = next;
            quant = true;
        }
        Ok((anchor, quant, depth))
    }

    fn collating(&self, lo: usize, hi: usize) -> Res<u32> {
        if lo == hi {
            return invalid("empty collating or equivalence element");
        }
        let (cp, next) = read_char(self.s, lo, self.utf8);
        if next != hi {
            return invalid("unsupported multi-character collating element");
        }
        Ok(cp)
    }

    fn bracket(&mut self) -> Res<()> {
        let s = self.s;
        let negated = s.get(self.at) == Some(&b'^');
        self.at += usize::from(negated);
        let mut ranges: Vec<(u32, u32)> = vec![];
        let mut classes = [false; 12];
        let mut first = true;
        let mut prev = None;
        loop {
            let Some(&b) = s.get(self.at) else {
                return invalid("unterminated bracket expression");
            };
            if b == b']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            if let Some(kind) = is_named(s, self.at)
                && let Some(close) = close_of(s, self.at + 2, kind)
            {
                let lo = self.at + 2;
                self.at = close + 2;
                if kind == b':' {
                    let Some(i) = CLASSES.iter().position(|c| c.0.as_bytes() == &s[lo..close])
                    else {
                        return invalid("unknown POSIX character class");
                    };
                    classes[i] = true;
                    prev = None;
                } else {
                    let cp = self.collating(lo, close)?;
                    ranges.push((cp, cp));
                    prev = (kind == b'.').then_some(cp);
                }
                continue;
            }
            if let Some(lo) = prev
                && b == b'-'
                && s.get(self.at + 1).is_some_and(|b| *b != b']')
            {
                self.at += 1;
                let named =
                    is_named(s, self.at).and_then(|k| close_of(s, self.at + 2, k).map(|c| (k, c)));
                let hi = match named {
                    Some((b'.', close)) => {
                        let from = self.at + 2;
                        self.at = close + 2;
                        self.collating(from, close)?
                    }
                    Some(_) => return invalid("invalid range endpoint in bracket expression"),
                    None => {
                        let (cp, next) = read_unit(s, self.at, self.utf8)?;
                        self.at = next;
                        cp
                    }
                };
                if lo > hi {
                    return invalid("inverted range in bracket expression");
                }
                ranges.pop();
                ranges.push((lo, hi));
                prev = None;
                continue;
            }
            let (cp, next) = read_unit(s, self.at, self.utf8)?;
            self.at = next;
            ranges.push((cp, cp));
            prev = Some(cp);
        }
        let mut body = String::new();
        let max = if self.utf8 { 0x10_ffff } else { 0xff };
        for (lo, hi) in ranges.into_iter().filter(|r| r.0 <= max) {
            let hi = hi.min(max);
            push_cp(&mut body, lo);
            if hi > lo {
                body.push('-');
                push_cp(&mut body, hi);
            }
        }
        for (name, unicode) in CLASSES.iter().zip(classes).filter(|c| c.1).map(|c| c.0) {
            if self.utf8 {
                body.push_str(unicode);
            } else {
                body.push_str(&format!("[:{name}:]"));
            }
        }
        if body.is_empty() {
            self.out.push_str(if negated { "." } else { NOTHING });
        } else {
            self.out.push_str(if negated { "[^" } else { "[" });
            self.out.push_str(&body);
            self.out.push(']');
        }
        Ok(())
    }
}

/// Translates an AWK ERE. Redundant groups are dropped so that only meaningful nesting
/// counts against the depth limit.
fn translate(pat: &[u8], utf8: bool, posix: bool, paragraph: bool) -> Res<String> {
    const UNMATCHED: &str = "unmatched '(' in regular expression";
    const NO_ATOM: &str = "quantifier without preceding atom";
    let mut t = Translator {
        s: pat,
        at: 0,
        utf8,
        max_depth: DEPTH_LIMIT - u32::from(paragraph),
        out: String::with_capacity(pat.len() + 16),
        opens: vec![],
    };
    let mut stack = vec![Frame::default()];
    while let Some(&b) = pat.get(t.at) {
        if b == b'(' {
            t.at += 1;
            if t.at >= pat.len() {
                return invalid(UNMATCHED);
            }
            stack.push(Frame {
                start: t.out.len(),
                ..Frame::default()
            });
            continue;
        }
        // A lone `)` is an ordinary character.
        if b == b')' && stack.len() > 1 {
            t.at += 1;
            let g = stack.pop().expect("open group");
            let quantified = match pat.get(t.at) {
                Some(b'*' | b'+' | b'?') => true,
                Some(b'{') => matches!(interval(pat, t.at)?, Interval::Yes(..)),
                _ => false,
            };
            let wrap =
                g.alt || g.atoms == 0 || (quantified && (g.atoms != 1 || g.anchor || g.quant));
            let one = !wrap && g.atoms == 1;
            let (mut depth, mut anchor, mut quant) = (g.depth, one && g.anchor, one && g.quant);
            let mut dollar = !wrap && g.dollar;
            let mut atoms = if wrap { 1 } else { g.atoms };
            if wrap {
                depth += 1;
                if depth >= t.max_depth {
                    return Err(Error::TooDeep);
                }
                t.opens.push(g.start);
                t.out.push(')');
            }
            if quantified {
                (anchor, quant, depth) = t.quantifiers(g.start, anchor, quant, depth)?;
                dollar = false;
                atoms = 1;
            }
            let top = stack.last_mut().expect("root frame");
            top.depth = top.depth.max(depth);
            top.atoms += atoms;
            (top.anchor, top.quant, top.dollar) = (anchor, quant, dollar);
            continue;
        }
        let top = stack.last_mut().expect("root frame");
        if b == b'|' {
            t.at += 1;
            t.out.push('|');
            *top = Frame {
                start: top.start,
                depth: top.depth,
                alt: true,
                ..Frame::default()
            };
            continue;
        }
        let start = t.out.len();
        let mut anchor = false;
        match b {
            b'*' | b'+' | b'?' => return invalid(NO_ATOM),
            b'[' => {
                t.at += 1;
                t.bracket()?;
            }
            b'.' => {
                t.at += 1;
                t.out.push('.');
            }
            b'^' | b'$' => {
                if b == b'^' && top.dollar {
                    return invalid("invalid anchor sequence '$^'");
                }
                t.at += 1;
                t.out.push(b as char);
                anchor = true;
            }
            b'{' => {
                let is_interval = matches!(interval(pat, t.at)?, Interval::Yes(..));
                if posix && is_interval {
                    return invalid(NO_ATOM);
                }
                t.at += 1;
                push_cp(&mut t.out, u32::from(b'{'));
            }
            _ => {
                let (cp, next) = read_unit(pat, t.at, utf8)?;
                t.at = next;
                if cp > 0x10_ffff || (!utf8 && cp > 0xff) {
                    t.out.push_str(NOTHING);
                } else {
                    push_cp(&mut t.out, cp);
                }
            }
        }
        let (anc, quant, depth) = t.quantifiers(start, anchor, false, 0)?;
        top.depth = top.depth.max(depth);
        top.atoms += 1;
        (top.anchor, top.quant, top.dollar) = (anc, quant, b == b'$' && !quant);
    }
    if stack.len() != 1 {
        return invalid(UNMATCHED);
    }
    t.opens.sort_unstable();
    let size = 8 + t.out.len() + 3 * t.opens.len();
    if size > lru::MAX_BYTES {
        return Err(Error::TooBig);
    }
    let mut full = String::with_capacity(size + 8);
    full.push_str(if utf8 { "(?s)" } else { "(?s-u)" });
    if paragraph {
        full.push_str("(?:\\n|");
    }
    let mut from = 0;
    for at in t.opens {
        full.push_str(&t.out[from..at]);
        full.push_str("(?:");
        from = at;
    }
    full.push_str(&t.out[from..]);
    if paragraph {
        full.push(')');
    }
    Ok(full)
}

/// The text `pat` stands for when it has no operators and is not empty.
fn plain(pat: &[u8], utf8: bool) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(&b) = pat.get(at) {
        if b"^$.*+?()[]{}|".contains(&b) {
            return None;
        }
        let (cp, next) = read_unit(pat, at, utf8).ok()?;
        at = next;
        if utf8 {
            // Raw bytes need the character-boundary rules of the general engine.
            let c = char::from_u32(cp)?;
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            out.push(u8::try_from(cp).ok()?);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Patterns that need no automaton, with their estimated extra size. `paragraph` also
/// accepts a newline as a match.
fn simple_engine(pat: &[u8], utf8: bool, paragraph: bool) -> Option<(Engine, usize)> {
    let finder = |s: &[u8]| Engine::Literal(Box::new(memmem::Finder::new(s).into_owned()));
    let text = |p: &[u8]| literal(p, utf8);
    let max = MAX_ARMS - usize::from(paragraph);
    if let Some(mut arms) = literal_arms(pat, utf8, max) {
        let newline = b"\n".to_vec();
        if paragraph {
            arms.retain(|a| *a != newline);
            arms.insert(0, newline);
        }
        if arms.len() == 1 {
            let n = arms[0].len();
            return Some((finder(&arms[0]), n));
        }
        let limit = if utf8 { 128 } else { 255 };
        if arms.iter().all(|a| a.len() == 1 && a[0] < limit) {
            let mut has = [0; 4];
            arms.iter().for_each(|a| add_byte(&mut has, a[0]));
            return Some((Engine::Set(Box::new(ByteSet::from_bitmap(&has)), false), 64));
        }
        if let Some(t) = Teddy::from_bytes(&arms, false) {
            let n: usize = arms.iter().map(Vec::len).sum();
            return Some((Engine::Literals(Box::new(t)), n + 512));
        }
        return None;
    }
    let inner = strip_parens(pat);
    let set = |has: [usize; 4]| Box::new(ByteSet::from_bitmap(&has));
    if let Some((mut has, next)) = byte_set(inner, utf8) {
        match (&inner[next..], paragraph) {
            (b"", _) => {
                if paragraph {
                    add_byte(&mut has, b'\n');
                }
                return Some((Engine::Set(set(has), false), 64));
            }
            (b"+", false) => return Some((Engine::Set(set(has), true), 64)),
            _ => {}
        }
    }
    if paragraph {
        return None;
    }
    // A plain character before a bracket expression is a set of one.
    let head = match inner {
        [b, b'[', ..] if is_safe(*b) => {
            let mut has = [0; 4];
            add_byte(&mut has, *b);
            Some((has, 1))
        }
        _ => byte_set(inner, utf8),
    };
    if let Some((head, next)) = head
        && let Some((tail, n)) = byte_set(&inner[next..], utf8)
        && inner[next + n..] == *b"*"
    {
        let sets = [*set(head), *set(tail)];
        return Some((Engine::SetRun(Box::new(sets)), 128));
    }
    if let Some(rest) = pat.strip_prefix(b"^") {
        if let Some(s) = rest.strip_suffix(b"$").and_then(text) {
            let n = s.len();
            return Some((Engine::Exact(s.into()), n));
        }
        if let Some(s) = text(rest) {
            let n = s.len();
            return Some((Engine::Prefix(s.into(), None), n));
        }
        let at = memchr::memchr(b'[', rest)?;
        let (has, n) = byte_set(&rest[at..], utf8)?;
        let s = text(&rest[..at])?;
        let size = s.len() + 64;
        return (at + n == rest.len()).then(|| (Engine::Prefix(s.into(), Some(set(has))), size));
    }
    let s = text(pat.strip_suffix(b"$")?)?;
    let n = s.len();
    Some((Engine::Suffix(s.into()), n))
}

fn add_byte(has: &mut [usize; 4], b: u8) {
    has[usize::from(b >> 6)] |= 1 << (b & 63);
}

/// The alternatives of a pattern that has no other operators.
fn literal_arms(pat: &[u8], utf8: bool, max: usize) -> Option<Vec<Vec<u8>>> {
    let arms = alternatives(strip_parens(pat))?;
    if arms.len() > max {
        return None;
    }
    arms.iter().map(|a| plain(a, utf8)).collect()
}

/// `pat` if it is a single literal, possibly in parentheses.
fn literal(pat: &[u8], utf8: bool) -> Option<Vec<u8>> {
    literal_arms(pat, utf8, 1)?.pop()
}

/// Reads a bracket expression over single bytes without named classes, and returns the
/// offset after it.
fn byte_set(pat: &[u8], utf8: bool) -> Option<([usize; 4], usize)> {
    let inner = pat.strip_prefix(b"[")?;
    let negated = inner.first() == Some(&b'^');
    if negated && utf8 {
        return None;
    }
    let limit = if utf8 { 128 } else { 256 };
    let mut set = [0; 4];
    let start = 1 + usize::from(negated);
    let mut at = start;
    let mut prev: Option<u32> = None;
    loop {
        let b = *pat.get(at)?;
        if b == b']' && at > start {
            break;
        }
        if is_named(pat, at).is_some() {
            return None;
        }
        let range = b == b'-' && prev.is_some() && pat.get(at + 1).is_some_and(|b| *b != b']');
        at += usize::from(range);
        if range && is_named(pat, at).is_some() {
            return None;
        }
        let (cp, next) = read_unit(pat, at, utf8).ok()?;
        if cp >= limit {
            return None;
        }
        let lo = if range { prev? } else { cp };
        for c in lo..=cp {
            add_byte(&mut set, c as u8);
        }
        prev = (!range).then_some(cp);
        at = next;
    }
    if negated {
        set = set.map(|w| !w);
    }
    (set != [0; 4]).then_some((set, at + 1))
}

/// Offset after the bracket expression that starts at `at`.
fn skip_bracket(s: &[u8], at: usize) -> usize {
    let mut i = at + 1 + usize::from(s.get(at + 1) == Some(&b'^'));
    let first = i;
    while i < s.len() {
        if s[i] == b']' && i > first {
            return i + 1;
        }
        i = match is_named(s, i).and_then(|k| close_of(s, i + 2, k)) {
            Some(close) => close + 2,
            None => i + 1 + usize::from(s[i] == b'\\'),
        };
    }
    s.len()
}

/// Splits a pattern at the `|` outside groups and brackets. `None` if a group is not closed
/// or a `)` stands alone.
fn alternatives(pat: &[u8]) -> Option<Vec<&[u8]>> {
    let (mut out, mut from, mut at, mut depth) = (vec![], 0, 0, 0usize);
    while at < pat.len() {
        match pat[at] {
            b'\\' => at += 1,
            b'[' => {
                at = skip_bracket(pat, at);
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            b'|' if depth == 0 => {
                out.push(&pat[from..at]);
                from = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    out.push(pat.get(from..)?);
    (depth == 0).then_some(out)
}

/// Drops parentheses around the whole pattern.
fn strip_parens(mut pat: &[u8]) -> &[u8] {
    while let [b'(', inner @ .., b')'] = pat {
        // The last `)` must close the first `(` and must not be escaped.
        if alternatives(inner).is_none() {
            break;
        }
        pat = inner;
    }
    pat
}

/// Literal text of at least two bytes that every match contains, unless the pattern has
/// alternatives outside groups.
fn required_runs(pat: &[u8], utf8: bool) -> Option<Vec<Vec<u8>>> {
    const MAX_RUNS: usize = 8;
    let (mut runs, mut cur) = (vec![], vec![]);
    let mut end = |cur: &mut Vec<u8>| {
        let run = std::mem::take(cur);
        if run.len() >= 2 && runs.len() < MAX_RUNS && !runs.contains(&run) {
            runs.push(run);
        }
    };
    let limit = if utf8 { 128 } else { 256 };
    let (mut at, mut depth) = (0, 0);
    while let Some(&b) = pat.get(at) {
        match b {
            b'[' => {
                end(&mut cur);
                at = skip_bracket(pat, at);
                continue;
            }
            b'(' => {
                end(&mut cur);
                depth += 1;
            }
            // Also a `)` that is an ordinary character.
            b')' | b'|' if depth == 0 => return None,
            b')' => depth -= 1,
            b'\\' if depth > 0 => at += 1,
            _ if depth > 0 => {}
            b'.' | b'^' | b'$' | b'*' | b'+' | b'?' | b'}' => end(&mut cur),
            b'{' => {
                end(&mut cur);
                let Ok(Interval::Yes(_, _, next)) = interval(pat, at) else {
                    return None;
                };
                at = next;
                continue;
            }
            _ => {
                let (cp, next) = read_unit(pat, at, utf8).ok()?;
                at = next;
                let (mut optional, mut repeated) = (false, false);
                while let Some(q) = pat.get(at) {
                    match q {
                        b'*' | b'?' => optional = true,
                        b'+' => repeated = true,
                        b'{' => {
                            let Ok(Interval::Yes(min, max, next)) = interval(pat, at) else {
                                return None;
                            };
                            optional |= min == 0;
                            repeated |= max != Some(1);
                            at = next;
                            continue;
                        }
                        _ => break,
                    }
                    at += 1;
                }
                if optional || cp >= limit || cp == 10 {
                    end(&mut cur);
                } else {
                    cur.push(cp as u8);
                    if repeated {
                        end(&mut cur);
                    }
                }
                continue;
            }
        }
        at += 1;
    }
    if depth != 0 {
        return None;
    }
    end(&mut cur);
    Some(runs)
}

/// Text that every match of the pattern contains, and whether containing it is enough.
pub fn prefilter(pat: &[u8], utf8: bool, posix: bool) -> (Prefilter, bool) {
    const UNKNOWN: (Prefilter, bool) = (Prefilter::Any, false);
    if pat.is_empty() {
        return UNKNOWN;
    }
    if let Some(v) = literal_arms(pat, utf8, prefilter::MAX_ANY + 1) {
        return prefilter::from_literals(v);
    }
    let inner = strip_parens(pat);
    let bare = inner.strip_prefix(b"^").unwrap_or(inner);
    let bare = bare.strip_suffix(b"$").unwrap_or(bare);
    if bare.len() < inner.len()
        && let Some(s) = literal(bare, utf8)
    {
        return (Prefilter::Lit(s), false);
    }
    if pat.len() > 4096 {
        return UNKNOWN;
    }
    if inner.len() >= 4
        && let Some(runs) = required_runs(inner, utf8)
        && runs.len() >= 2
    {
        return (prefilter::from_runs(runs), false);
    }
    let parsed = translate(pat, utf8, posix, false).and_then(|t| parse(&t, utf8));
    let Ok(parsed) = parsed else {
        return UNKNOWN;
    };
    let info = parsed.info();
    let texts = info.required_literals.iter();
    let texts = texts.map(|l| (!l.fold && !l.text.is_empty()).then(|| l.text.clone().into_bytes()));
    match texts.collect::<Option<Vec<_>>>() {
        Some(v) => (prefilter::from_literals(v).0, false),
        None => UNKNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(pat: &str, text: &[u8]) -> Option<(usize, usize)> {
        let re = Regex::new(pat.as_bytes(), true, false, false).unwrap();
        re.find(text).map(|m| (m.start, m.end))
    }

    #[test]
    fn prefers_the_longest_match() {
        assert_eq!(span("a|ab|abc", b"xabcd"), Some((1, 4)));
        assert_eq!(span("a?(ab)?", b"ab"), Some((0, 2)));
        assert_eq!(span("(a|ab)(c|bcd)*", b"xabcabcy"), Some((1, 4)));
        assert_eq!(span("x*", b"aaa"), Some((0, 0)));
    }

    #[test]
    fn handles_ere_corner_cases() {
        assert_eq!(span("a)", b"xa)"), Some((1, 3)));
        assert_eq!(span("a{,2}", b"a{,2}"), Some((0, 5)));
        assert_eq!(span("a**", b"aa"), Some((0, 2)));
        assert_eq!(span("(^a)*b", b"ab"), Some((0, 2)));
        assert_eq!(span("[]a]+", b"x]a]"), Some((1, 4)));
        assert_eq!(
            span("[[:digit:][:alpha:]-]+", "..é-1.".as_bytes()),
            Some((2, 6))
        );
        for (pat, msg) in [
            ("(", "unmatched '(' in regular expression"),
            ("*a", "quantifier without preceding atom"),
            ("$^", "invalid anchor sequence '$^'"),
            ("a{256}", "repetition bound exceeds 255"),
            ("[z-a]", "inverted range in bracket expression"),
            ("[[:foo:]]", "unknown POSIX character class"),
        ] {
            let e = Regex::new(pat.as_bytes(), true, false, false).err();
            assert_eq!(e, Some(Error::Invalid(msg.into())), "{pat}");
        }
        let deep = format!("{}a{}", "(x".repeat(40), ")*".repeat(40));
        assert_eq!(
            Regex::new(deep.as_bytes(), true, false, false).err(),
            Some(Error::TooDeep)
        );
    }

    #[test]
    fn treats_ill_formed_bytes_as_characters() {
        assert_eq!(span("a.b", b"a\xffb"), Some((0, 3)));
        assert_eq!(span(r"\xff", b"\xc3\xa9\xff"), Some((2, 3)));
        assert_eq!(span(r"\xa9", "é".as_bytes()), None);
        assert_eq!(span(r"[^\xff]", b"\xff"), None);
        assert_eq!(span("^..$", b"\xe2\x82"), Some((0, 2)));
        assert_eq!(span("[[:print:]]", b"\xff"), None);
        assert_eq!(span("z", b"\xff\xfe\xc3\xa9z"), Some((4, 5)));
        assert_eq!(span("é+", b"\xff\xc3\xa9\xc3\xa9\xffx"), Some((1, 5)));
    }

    /// The engines for simple patterns must agree with the general one.
    #[test]
    fn simple_engines_agree_with_the_general_one() {
        let pats = [
            "ab|b|abc",
            "a|b",
            "(ab|ba)",
            "^ab",
            "^ab$",
            "ab$",
            "^a[bc]",
            "a[bc]*",
            "[ab][^c]*",
            "[ab]+",
            "[ab]",
            "b.*c",
            "(a|b)c",
            "ab.",
            "^a|b",
            "é|ab",
            "^é",
            "é$",
        ];
        let mut s = 11u64;
        let mut rnd = |n: usize| {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (s >> 40) as usize % n
        };
        for utf8 in [false, true] {
            for paragraph in [false, true] {
                for pat in pats {
                    let re = Regex::new(pat.as_bytes(), utf8, false, paragraph).unwrap();
                    let full = translate(pat.as_bytes(), utf8, false, paragraph).unwrap();
                    let parsed = parse(&full, utf8).unwrap();
                    let general = Regex {
                        engine: Engine::General(Box::new(General {
                            needs: None,
                            matcher: Matcher::from_parsed(&parsed, options()).unwrap(),
                            ascii: None,
                            scratch: RefCell::new(Scratch::new()),
                            spans: RefCell::default(),
                        })),
                        utf8,
                        bytes: 0,
                    };
                    for _ in 0..300 {
                        let n = rnd(9);
                        let text: Vec<u8> = (0..n)
                            .flat_map(|_| {
                                [&b"a"[..], b"b", b"c", b"\n", "é".as_bytes(), b"\xc3"][rnd(6)]
                            })
                            .copied()
                            .collect();
                        assert_eq!(
                            re.is_match(&text),
                            general.is_match(&text),
                            "{pat} {text:?}"
                        );
                        for from in 0..=text.len() {
                            let got = re.find_at(&text, from);
                            let want = general.find_at(&text, from);
                            assert_eq!(got, want, "{pat} {text:?} {from}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn single_byte_matches_may_split_characters() {
        // The first alternative is empty, so the end comes from the longest-match DFA.
        let re = Regex::new(b"b*|.[\\xc3]", false, false, false).unwrap();
        assert_eq!(re.find(b" \xc3\xa9"), Some(0..2));
    }
}
