//! POSIX ERE matching with AWK extensions and leftmost-longest spans.
//!
//! Patterns are translated to `regex-automata` syntax. That engine prefers the first
//! alternative, so a general search runs in two steps: the ordinary search supplies the
//! leftmost start (which both rules agree on), then an anchored lazy DFA that keeps every
//! thread alive (`MatchKind::All`) extends it to the longest end. Literals and byte sets
//! skip both.
//!
//! In UTF-8 mode an ill-formed byte is a character of its own: `.` and negated sets match
//! it, `\xHH` names it, and it belongs to no class. Text with such bytes is searched
//! through a copy in which each one is replaced by an unassigned character.

use std::cell::{OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use hashbrown::HashMap;
use memchr::memmem;
use regex_automata::hybrid::dfa::{Cache as LazyCache, DFA};
use regex_automata::meta;
use regex_automata::nfa::thompson;
use regex_automata::util::syntax;
use regex_automata::{Anchored, Input, MatchKind};

use crate::utf;

/// Ill-formed byte `b` is searched as the character `RAW + b` (U+E0F80..=U+E0FFF). These
/// code points are unassigned, so like the byte itself they are in no named class.
const RAW: u32 = 0xe_0f00;
/// Code points used while parsing: a raw byte sits in the surrogate range.
const RAW_CP: u32 = 0xdc00;
/// A code point no text contains.
const NO_MATCH: u32 = 0x11_ffff;
const DUP_MAX: u32 = 255;
const DEPTH_LIMIT: u32 = 32;
const SIZE_LIMIT: usize = 256 << 20;
const CACHE_ENTRIES: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Invalid(&'static str),
    TooDeep,
    TooBig,
}

type Res<T> = Result<T, Error>;

fn invalid<T>(msg: &'static str) -> Res<T> {
    Err(Error::Invalid(msg))
}

enum Engine {
    Empty,
    Literal(Box<memmem::Finder<'static>>),
    /// One byte of a set, or a run of them. In UTF-8 mode the set is ASCII only.
    Set(Box<[bool; 256]>, bool),
    General(Box<General>),
}

struct General {
    re: meta::Regex,
    cache: RefCell<meta::Cache>,
    pattern: String,
    longest: OnceCell<(DFA, RefCell<LazyCache>)>,
}

pub struct Regex {
    engine: Engine,
    utf8: bool,
}

/// The text of one search, converted once when it contains ill-formed bytes.
pub struct Hay<'a> {
    text: &'a [u8],
    /// Converted copy and the offsets of the ill-formed bytes in `text`.
    mapped: Option<(Vec<u8>, Vec<usize>)>,
}

impl<'a> Hay<'a> {
    fn new(text: &'a [u8], check: bool) -> Hay<'a> {
        if !check || std::str::from_utf8(text).is_ok() {
            return Hay { text, mapped: None };
        }
        let mut copy = Vec::with_capacity(text.len() + 64);
        let mut raw = vec![];
        let mut at = 0;
        for chunk in text.utf8_chunks() {
            copy.extend_from_slice(chunk.valid().as_bytes());
            at += chunk.valid().len();
            for b in chunk.invalid() {
                raw.push(at);
                let c = char::from_u32(RAW + u32::from(*b)).expect("placeholder character");
                copy.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                at += 1;
            }
        }
        Hay {
            text,
            mapped: Some((copy, raw)),
        }
    }
}

/// Each ill-formed byte takes four bytes in the converted copy.
fn to_mapped(raw: &[usize], at: usize) -> usize {
    at + 3 * raw.partition_point(|p| *p < at)
}

fn from_mapped(raw: &[usize], at: usize) -> usize {
    // The i-th ill-formed byte starts at raw[i] + 3 * i in the copy.
    let (mut lo, mut hi) = (0, raw.len());
    while lo < hi {
        let mid = usize::midpoint(lo, hi);
        if raw[mid] + 3 * mid < at {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    at - 3 * lo
}

impl General {
    fn new(pattern: String, utf8: bool) -> Res<General> {
        let re = meta::Regex::builder()
            .syntax(syntax_config(utf8))
            .configure(
                meta::Config::new()
                    .nfa_size_limit(Some(SIZE_LIMIT))
                    .utf8_empty(utf8),
            )
            .build(&pattern)
            .map_err(|_| Error::TooBig)?;
        let cache = RefCell::new(re.create_cache());
        Ok(General {
            re,
            cache,
            pattern,
            longest: OnceCell::new(),
        })
    }

    fn is_match(&self, text: &[u8]) -> bool {
        let input = Input::new(text).earliest(true);
        self.re
            .search_half_with(&mut self.cache.borrow_mut(), &input)
            .is_some()
    }

    fn find(&self, text: &[u8], from: usize, utf8: bool) -> Option<Range<usize>> {
        let input = Input::new(text).range(from..);
        let m = self.re.search_with(&mut self.cache.borrow_mut(), &input)?;
        let (dfa, cache) = self.longest.get_or_init(|| {
            let dfa = DFA::builder()
                .syntax(syntax_config(utf8))
                .thompson(thompson::Config::new().utf8(utf8).nfa_size_limit(None))
                .configure(
                    DFA::config()
                        .match_kind(MatchKind::All)
                        .cache_capacity(8 << 20)
                        .skip_cache_capacity_check(true),
                )
                .build(&self.pattern)
                .expect("the pattern already compiled once");
            let cache = RefCell::new(dfa.create_cache());
            (dfa, cache)
        });
        let input = Input::new(text).range(m.start()..).anchored(Anchored::Yes);
        let end = dfa
            .try_search_fwd(&mut cache.borrow_mut(), &input)
            .expect("the lazy DFA has no quit bytes and never gives up")
            .map_or(m.end(), |h| h.offset());
        Some(m.start()..end)
    }
}

fn syntax_config(utf8: bool) -> syntax::Config {
    syntax::Config::new()
        .unicode(utf8)
        .utf8(utf8)
        .dot_matches_new_line(true)
        .nest_limit(10_000)
}

impl Regex {
    /// Compiles `pat`. `paragraph` also accepts a newline as a match, for field splitting
    /// when `RS` is empty.
    pub fn new(pat: &[u8], utf8: bool, posix: bool, paragraph: bool) -> Res<Regex> {
        let translated = translate(pat, utf8, posix, paragraph)?;
        let done = |engine| Ok(Regex { engine, utf8 });
        if !paragraph {
            if pat.is_empty() {
                return done(Engine::Empty);
            }
            if let Some(lit) = literal(pat, utf8) {
                return done(Engine::Literal(Box::new(
                    memmem::Finder::new(&lit).into_owned(),
                )));
            }
            if let Some((set, plus)) = byte_set(pat, utf8) {
                return done(Engine::Set(set, plus));
            }
        }
        done(Engine::General(Box::new(General::new(translated, utf8)?)))
    }

    /// Prepares `text` for repeated searches.
    pub fn hay<'a>(&self, text: &'a [u8]) -> Hay<'a> {
        Hay::new(text, self.utf8 && matches!(self.engine, Engine::General(_)))
    }

    /// Leftmost-longest match starting at or after `from`. `^` matches only at offset 0.
    pub fn find_at(&self, hay: &Hay, from: usize) -> Option<Range<usize>> {
        let text = hay.text;
        match &self.engine {
            Engine::Empty => Some(from..from),
            Engine::Literal(f) => {
                let lo = from + f.find(&text[from..])?;
                Some(lo..lo + f.needle().len())
            }
            Engine::Set(set, plus) => {
                let lo = from + text[from..].iter().position(|b| set[*b as usize])?;
                let mut hi = lo + 1;
                while *plus && hi < text.len() && set[text[hi] as usize] {
                    hi += 1;
                }
                Some(lo..hi)
            }
            Engine::General(g) => match &hay.mapped {
                None => g.find(text, from, self.utf8),
                Some((copy, raw)) => {
                    let m = g.find(copy, to_mapped(raw, from), self.utf8)?;
                    Some(from_mapped(raw, m.start)..from_mapped(raw, m.end))
                }
            },
        }
    }

    pub fn find(&self, text: &[u8]) -> Option<Range<usize>> {
        self.find_at(&self.hay(text), 0)
    }

    pub fn is_match(&self, text: &[u8]) -> bool {
        match &self.engine {
            Engine::Empty => true,
            Engine::Literal(f) => f.find(text).is_some(),
            Engine::Set(set, _) => text.iter().any(|b| set[*b as usize]),
            Engine::General(g) => match self.hay(text).mapped {
                None => g.is_match(text),
                Some((copy, _)) => g.is_match(&copy),
            },
        }
    }

    /// The literal this pattern is, if it is one.
    pub fn as_literal(&self) -> Option<&memmem::Finder<'static>> {
        match &self.engine {
            Engine::Literal(f) => Some(f),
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
    map: HashMap<(Vec<u8>, bool), Rc<Regex>>,
    /// The most recent entry: loops usually reuse one pattern.
    last: Option<(Vec<u8>, bool, Rc<Regex>)>,
}

impl Cache {
    pub fn new(utf8: bool, posix: bool) -> Cache {
        Cache {
            utf8,
            posix,
            map: HashMap::new(),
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
        let key = (pat.to_vec(), paragraph);
        let re = match self.map.get(&key) {
            Some(re) => re.clone(),
            None => {
                let re = Rc::new(Regex::new(pat, self.utf8, self.posix, paragraph)?);
                if self.map.len() >= CACHE_ENTRIES {
                    self.map.clear();
                }
                self.map.insert(key, re.clone());
                re
            }
        };
        self.last = Some((pat.to_vec(), paragraph, re.clone()));
        Ok(re)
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

/// Writes a code point as an escape, or nothing when no text can contain it.
fn push_cp(out: &mut String, cp: u32, utf8: bool) {
    let cp = if utf8 && (0xdc80..=0xdcff).contains(&cp) {
        cp - RAW_CP + RAW
    } else {
        cp
    };
    match u8::try_from(cp) {
        Ok(b) if b.is_ascii_alphanumeric() => out.push(b as char),
        Ok(b) => out.push_str(&format!("\\x{b:02x}")),
        Err(_) => out.push_str(&format!("\\u{{{cp:x}}}")),
    }
}

const NOTHING_UTF8: &str = r"[^\x00-\u{10ffff}]";
const NOTHING_BYTES: &str = r"[^\x00-\xff]";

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
        for (lo, hi) in ranges {
            // Raw bytes live in the surrogate block, which is not contiguous with the
            // characters around it once translated.
            let parts: &[(u32, u32)] = if self.utf8 {
                &[(0, 0xd7ff), (0xdc80, 0xdcff), (0xe000, 0x10_ffff)]
            } else {
                &[(0, 0xff)]
            };
            for (a, b) in parts {
                let (lo, hi) = (lo.max(*a), hi.min(*b));
                if lo > hi {
                    continue;
                }
                push_cp(&mut body, lo, self.utf8);
                if hi > lo {
                    body.push('-');
                    push_cp(&mut body, hi, self.utf8);
                }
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
            self.out
                .push_str(if negated { "." } else { self.nothing() });
        } else {
            self.out.push_str(if negated { "[^" } else { "[" });
            self.out.push_str(&body);
            self.out.push(']');
        }
        Ok(())
    }

    fn nothing(&self) -> &'static str {
        if self.utf8 {
            NOTHING_UTF8
        } else {
            NOTHING_BYTES
        }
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
                push_cp(&mut t.out, u32::from(b'{'), utf8);
            }
            _ => {
                let (cp, next) = read_unit(pat, t.at, utf8)?;
                t.at = next;
                if cp > 0x10_ffff || (!utf8 && cp > 0xff) {
                    t.out.push_str(t.nothing());
                } else {
                    push_cp(&mut t.out, cp, utf8);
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
    let mut full = String::with_capacity(t.out.len() + 3 * t.opens.len() + 8);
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

/// The text `pat` stands for when it has no operators.
fn literal(pat: &[u8], utf8: bool) -> Option<Vec<u8>> {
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
    Some(out)
}

/// `[...]` or `[...]+` over single bytes without named classes.
fn byte_set(pat: &[u8], utf8: bool) -> Option<(Box<[bool; 256]>, bool)> {
    let inner = pat.strip_prefix(b"[")?;
    let negated = inner.first() == Some(&b'^');
    if negated && utf8 {
        return None;
    }
    let limit = if utf8 { 128 } else { 256 };
    let mut set = Box::new([false; 256]);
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
            set[c as usize] = true;
        }
        prev = (!range).then_some(cp);
        at = next;
    }
    if negated {
        set.iter_mut().for_each(|b| *b = !*b);
    }
    match &pat[at + 1..] {
        b"" => Some((set, false)),
        b"+" => Some((set, true)),
        _ => None,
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
            assert_eq!(e, Some(Error::Invalid(msg)), "{pat}");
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

    #[test]
    fn single_byte_matches_may_split_characters() {
        // The first alternative is empty, so the end comes from the longest-match DFA.
        let re = Regex::new(b"b*|.[\\xc3]", false, false, false).unwrap();
        assert_eq!(re.find(b" \xc3\xa9"), Some(0..2));
    }

    #[test]
    fn maps_offsets_both_ways() {
        let text = b"a\xffb\xfe\xfdc";
        let hay = Hay::new(text, true);
        let (copy, raw) = hay.mapped.unwrap();
        assert_eq!(copy.len(), text.len() + 9);
        for at in 0..=text.len() {
            assert_eq!(from_mapped(&raw, to_mapped(&raw, at)), at);
        }
    }
}
