//! The pattern reader shared by the default dialect and `-P`.
//!
//! Both dialects build the same arena of [`Part`] nodes. Refusals carry byte offsets and wording
//! that end up in `hgrep: regex: ...` messages, so their order and spans matter.
use super::sets::{self, RAW_BASE, SCALARS, Set};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub from: usize,
    pub to: usize,
    pub why: String,
}

pub type Res<T> = Result<T, Refused>;

fn refuse<T>(from: usize, to: usize, why: impl Into<String>) -> Res<T> {
    Err(Refused {
        from,
        to,
        why: why.into(),
    })
}

pub const INF: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookKind {
    PosAhead,
    NegAhead,
    PosBehind,
    NegBehind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Boundary,
    NotBoundary,
    Start,
    End,
    StartHalf,
    EndHalf,
}

#[derive(Clone, Debug)]
pub enum Part {
    Nothing,
    Sym(usize),
    AtEnd,
    AtStart,
    LineStart(bool),
    LineEnd(bool),
    Series(Vec<usize>),
    Choice(Vec<usize>),
    Repeat {
        body: usize,
        min: u64,
        max: u64,
        possessive: bool,
        lazy: bool,
    },
    Capture {
        idx: usize,
        body: usize,
    },
    /// `(?!X)` over one symbol, the only lookaround of the default dialect.
    Not {
        set: usize,
        unicode: bool,
    },
    WordBound {
        set: usize,
        unicode: bool,
        kind: Bound,
    },
    StartSearch,
    EndTextOptNl(bool),
    Atomic(usize),
    Look {
        kind: LookKind,
        body: usize,
    },
    Backref {
        idx: usize,
        icase: bool,
        unicode: bool,
    },
    ResetStart,
    Grapheme {
        raw: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Flags {
    pub icase: bool,
    pub unicode: bool,
    pub dotall: bool,
    pub multiline: bool,
    pub crlf: bool,
    pub extended: bool,
    pub swap_greed: bool,
}

impl Flags {
    pub fn new(unicode: bool) -> Flags {
        Flags {
            icase: false,
            unicode,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FrameKind {
    Plain,
    Not,
    BranchReset { base: usize, max: usize },
    Capture(usize),
    Atomic,
    Look(LookKind),
}

struct Frame {
    repeat_depth: usize,
    alts: Vec<Vec<usize>>,
    outer: Flags,
    open: usize,
    kind: FrameKind,
    sym_unicode: bool,
}

/// The result of reading a pattern.
#[derive(Clone, Debug)]
pub struct Tree {
    pub root: usize,
    pub parts: Vec<Part>,
    pub sets: Vec<Set>,
    pub captures: usize,
    /// Name to 1-based group index.
    pub names: HashMap<String, usize>,
    pub has_upper: bool,
    pub newline_at: Option<usize>,
    pub cr_at: Option<usize>,
    pub nul_at: Option<usize>,
    /// Bodies of each capture slot; branch resets can give a slot several.
    pub group_bodies: Vec<usize>,
    /// Lookbehind bodies written with a top-level `|`.
    pub look_top_alts: Vec<usize>,
    pub unicode_at_end: bool,
}

const MAX_BYTES: usize = 1 << 20;
const MAX_ATOMS: usize = 16384;
const MAX_CAPTURES: usize = 16384;
const DEPTH: usize = 32;
const REPEAT_DEPTH: usize = 250;
const MAX_NODES: u64 = 2_097_152;
pub const PCRE_MAX_REPEAT: u64 = 65535;
const PCRE_DEPTH: usize = 250;
const PCRE_MAX_NODES: usize = 16384;

struct Item {
    set: Set,
    scalar: bool,
}

struct RefCheck {
    node: usize,
    idx: usize,
    name: String,
    from: usize,
    to: usize,
}

struct Parser<'a> {
    text: &'a str,
    b: &'a [u8],
    at: usize,
    flags: Flags,
    pcre: bool,
    in_quote: bool,
    in_neg_class: bool,
    parts: Vec<Part>,
    sets: Vec<Set>,
    set_ids: HashMap<Set, usize>,
    cache: HashMap<&'static str, Set>,
    captures: usize,
    slots: usize,
    names: HashMap<String, usize>,
    has_upper: bool,
    nl: Option<usize>,
    cr: Option<usize>,
    nul: Option<usize>,
    refs: Vec<RefCheck>,
    group_bodies: Vec<Option<usize>>,
    look_top_alts: Vec<usize>,
}

/// Reads the default dialect.
pub fn parse(text: &str, flags: Flags) -> Res<Tree> {
    let t = read(text, flags, false).map_err(|r| clamp(text, r))?;
    if node_cost(&t.parts, t.root) > MAX_NODES {
        return refuse(
            0,
            text.len(),
            format!("the pattern exceeds the {MAX_NODES} node budget"),
        );
    }
    Ok(t)
}

/// Reads the PCRE2 dialect. Unlike the default dialect its spans are not clamped.
pub fn parse_pcre(text: &str, flags: Flags) -> Res<Tree> {
    read(text, flags, true)
}

fn clamp(text: &str, r: Refused) -> Refused {
    let mut from = r.from.min(text.len());
    while !text.is_char_boundary(from) {
        from -= 1;
    }
    let mut to = r.to.min(text.len()).max(from);
    while !text.is_char_boundary(to) {
        to += 1;
    }
    Refused {
        from,
        to,
        why: r.why,
    }
}

fn read(text: &str, flags: Flags, pcre: bool) -> Res<Tree> {
    if text.len() > MAX_BYTES {
        return Err(clamp(
            text,
            Refused {
                from: MAX_BYTES,
                to: text.len(),
                why: format!("a pattern may be at most {MAX_BYTES} bytes"),
            },
        ));
    }
    let mut p = Parser {
        text,
        b: text.as_bytes(),
        at: 0,
        flags,
        pcre,
        in_quote: false,
        in_neg_class: false,
        parts: vec![],
        sets: vec![],
        set_ids: HashMap::new(),
        cache: HashMap::new(),
        captures: 0,
        slots: 0,
        names: HashMap::new(),
        has_upper: false,
        nl: None,
        cr: None,
        nul: None,
        refs: vec![],
        group_bodies: vec![],
        look_top_alts: vec![],
    };
    let root = p.tree()?;
    p.validate_refs()?;
    Ok(Tree {
        root,
        captures: p.slots,
        names: p.names,
        has_upper: p.has_upper,
        newline_at: p.nl,
        cr_at: p.cr,
        nul_at: p.nul,
        group_bodies: p
            .group_bodies
            .iter()
            .map(|b| b.unwrap_or(usize::MAX))
            .collect(),
        look_top_alts: p.look_top_alts,
        unicode_at_end: p.flags.unicode,
        parts: p.parts,
        sets: p.sets,
    })
}

fn node_cost(parts: &[Part], id: usize) -> u64 {
    match &parts[id] {
        Part::Nothing => 0,
        Part::Capture { body, .. } => node_cost(parts, *body).saturating_add(2),
        Part::Series(kids) => kids
            .iter()
            .fold(0u64, |t, k| t.saturating_add(node_cost(parts, *k))),
        Part::Choice(kids) => kids.iter().fold(kids.len() as u64 - 1, |t, k| {
            t.saturating_add(node_cost(parts, *k))
        }),
        Part::Repeat { body, min, max, .. } => {
            if *max == 0 {
                return 0;
            }
            let step = node_cost(parts, *body).max(1);
            if *max == INF {
                min.saturating_add(1).saturating_mul(step).saturating_add(1)
            } else {
                min.saturating_mul(step)
                    .saturating_add((max - min).saturating_mul(step.saturating_add(1)))
            }
        }
        _ => 1,
    }
}

fn is_flag(b: Option<u8>) -> bool {
    matches!(b, Some(b'i' | b'u' | b's' | b'm' | b'x' | b'U' | b'-'))
}

/// Whether `t[at..]` is a PCRE2 `{m}`, `{m,}`, `{m,n}` or `{,n}` quantifier.
fn is_brace_quant(t: &[u8], at: usize) -> bool {
    let digits = |mut k: usize| {
        while t.get(k).is_some_and(u8::is_ascii_digit) {
            k += 1;
        }
        k
    };
    let mut k = digits(at + 1);
    let has_min = k > at + 1;
    let (mut comma, mut has_max) = (false, false);
    if t.get(k) == Some(&b',') {
        comma = true;
        let e = digits(k + 1);
        has_max = e > k + 1;
        k = e;
    }
    t.get(k) == Some(&b'}') && (has_min || (comma && has_max))
}

/// Up to three octal digits starting at `start`: the next offset and the value.
pub fn octal(t: &[u8], start: usize) -> (usize, u32) {
    let (mut at, mut v) = (start, 0);
    while at - start < 3 && matches!(t.get(at), Some(b'0'..=b'7')) {
        v = v * 8 + u32::from(t[at] - b'0');
        at += 1;
    }
    (at, v)
}

/// Byte offset past a loose `Is` prefix, or 0.
fn is_prefix_len(raw: &str) -> usize {
    let (mut seen, mut after) = (0, 0);
    for (i, b) in raw.bytes().enumerate() {
        match b {
            b'=' | b':' => return 0,
            b'_' | b'-' | b' ' => continue,
            _ => {}
        }
        if seen == 0 && !b.eq_ignore_ascii_case(&b'i') {
            return 0;
        }
        if seen == 1 {
            if !b.eq_ignore_ascii_case(&b's') {
                return 0;
            }
            after = i + 1;
        }
        seen += 1;
    }
    if seen >= 3 { after } else { 0 }
}

fn normalize_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The two-letter general category code PCRE2 would read, in canonical case.
fn pcre_gc(raw: &str) -> Option<String> {
    let n = normalize_name(raw);
    if n.is_empty() || n.len() > 2 || !n.is_ascii() {
        return None;
    }
    let mut c = n[..1].to_ascii_uppercase();
    c.push_str(&n[1..]);
    const CODES: &str = " L M N P S Z C Lu Ll Lt Lm Lo Lc L& Mn Mc Me Nd Nl No Pc Pd Ps Pe Pi Pf Po Sm Sc Sk So Zs Zl Zp Cc Cf Cs Co Cn ";
    CODES.contains(&format!(" {c} ")).then_some(c)
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }

    fn peek_at(&self, k: usize) -> Option<u8> {
        self.b.get(self.at + k).copied()
    }

    fn char_at(&self, at: usize) -> char {
        self.text[at..].chars().next().unwrap_or('\0')
    }

    /// `x` ignores space and `#` comments; the default dialect also ignores Unicode space.
    fn skip_ws(&mut self) {
        if !self.flags.extended {
            return;
        }
        while let Some(b) = self.peek() {
            if (9..=13).contains(&b) || b == b' ' {
                self.at += 1;
            } else if b == b'#' {
                while self.peek().is_some_and(|c| c != b'\n') {
                    self.at += 1;
                }
            } else if b >= 128 && !self.pcre && self.char_at(self.at).is_whitespace() {
                self.at += self.char_at(self.at).len_utf8();
            } else {
                break;
            }
        }
    }

    fn token_gap(&mut self) {
        if !self.pcre {
            self.skip_ws();
        }
    }

    fn part(&mut self, p: Part) -> Res<usize> {
        if self.pcre && self.parts.len() >= PCRE_MAX_NODES {
            return refuse(
                self.at,
                self.at,
                "pattern exceeds the 16384 AST node budget",
            );
        }
        self.parts.push(p);
        Ok(self.parts.len() - 1)
    }

    fn set_id(&mut self, s: Set) -> Res<usize> {
        if let Some(id) = self.set_ids.get(&s) {
            return Ok(*id);
        }
        if self.sets.len() >= MAX_ATOMS {
            return refuse(
                0,
                self.b.len(),
                format!("a pattern may name at most {MAX_ATOMS} distinct atoms"),
            );
        }
        self.sets.push(s.clone());
        self.set_ids.insert(s, self.sets.len() - 1);
        Ok(self.sets.len() - 1)
    }

    fn symbol(&mut self, s: Set) -> Res<usize> {
        let id = self.set_id(s)?;
        self.part(Part::Sym(id))
    }

    fn table(&mut self, syntax: &'static str) -> Set {
        self.cache
            .entry(syntax)
            .or_insert_with(|| {
                if syntax == "pcre-word" {
                    sets::pcre_word()
                } else {
                    sets::class(syntax).unwrap_or_default()
                }
            })
            .clone()
    }

    fn word(&mut self) -> Set {
        match (self.flags.unicode, self.pcre) {
            (false, _) => sets::ascii_word(),
            (true, true) => self.table("pcre-word"),
            (true, false) => self.table(r"\w"),
        }
    }

    fn folded(&self, s: Set) -> Set {
        match (self.flags.icase, self.flags.unicode) {
            (false, _) => s,
            (true, true) => s.fold_unicode(),
            (true, false) => s.fold_ascii(),
        }
    }

    fn bytes_mode(&self) -> bool {
        !self.flags.unicode
    }

    fn negate(&self, s: &Set) -> Set {
        if self.bytes_mode() {
            s.byte_complement()
        } else {
            s.complement()
        }
    }

    fn note(&mut self, at: usize, c: u32) {
        if c == 10 && self.nl.is_none() {
            self.nl = Some(at);
        }
        if c == 13 && self.cr.is_none() {
            self.cr = Some(at);
        }
        if c == 0 && self.nul.is_none() {
            self.nul = Some(at);
        }
    }

    fn note_scalar(&mut self, c: u32) {
        if self.flags.icase || c >= SCALARS {
            return;
        }
        if (65..=90).contains(&c)
            || (c >= 128
                && char::from_u32(c).is_some_and(|ch| {
                    let mut l = ch.to_lowercase();
                    l.next() != Some(ch)
                }))
        {
            self.has_upper = true;
        }
    }

    fn new_frame(&self, open: usize, kind: FrameKind) -> Frame {
        Frame {
            repeat_depth: 0,
            alts: vec![vec![]],
            outer: self.flags,
            open,
            kind,
            sym_unicode: false,
        }
    }

    fn is_sym(&self, id: usize) -> bool {
        matches!(self.parts[id], Part::Sym(_))
    }

    fn tree(&mut self) -> Res<usize> {
        let mut stack: Vec<Frame> = vec![];
        let mut frame = self.new_frame(0, FrameKind::Plain);
        loop {
            self.skip_ws();
            let b = match self.peek() {
                None => {
                    if !stack.is_empty() {
                        return refuse(frame.open, self.at, "a group needs `)`");
                    }
                    return self.frame_part(frame);
                }
                Some(b) => b,
            };
            match b {
                b'|' => {
                    self.at += 1;
                    if let FrameKind::BranchReset { base, max } = frame.kind {
                        let max = max.max(self.captures);
                        self.captures = base;
                        frame.kind = FrameKind::BranchReset { base, max };
                    }
                    frame.alts.push(vec![]);
                    continue;
                }
                b'(' => {
                    self.open(&mut stack, &mut frame)?;
                    continue;
                }
                b')' => {
                    frame = self.close(&mut stack, frame)?;
                    continue;
                }
                b'\\' if self.pcre && matches!(self.peek_at(1), Some(b'Q' | b'E')) => {
                    self.quote(&mut frame)?;
                    continue;
                }
                _ => {}
            }
            let unicode = self.flags.unicode;
            let atom = if self.pcre && b == b'\\' {
                let look = |f: &Frame| matches!(f.kind, FrameKind::Look(_));
                let in_look = look(&frame) || stack.iter().any(look);
                self.pcre_backslash(in_look)?
            } else {
                self.atom()?
            };
            let part = self.quantified(atom, 0, &mut frame.repeat_depth)?;
            if self.is_sym(part) {
                frame.sym_unicode = unicode;
            }
            frame.alts.last_mut().unwrap().push(part);
        }
    }

    fn capture_frame(&mut self, open: usize, name: &str) -> Res<Frame> {
        if self.captures >= MAX_CAPTURES {
            return refuse(
                open,
                open + 1,
                if self.pcre {
                    "too many capture groups".to_string()
                } else {
                    format!("a pattern may name at most {MAX_CAPTURES} capture groups")
                },
            );
        }
        self.captures += 1;
        let idx = self.captures;
        if !name.is_empty()
            && let Some(prev) = self.names.insert(name.to_string(), idx)
            && prev != idx
        {
            return refuse(open, self.at, "duplicate capture group name");
        }
        if idx > self.group_bodies.len() {
            self.group_bodies.push(None);
        }
        self.slots = self.slots.max(idx);
        Ok(self.new_frame(open, FrameKind::Capture(idx)))
    }

    fn check_nest(&self, depth: usize, open: usize) -> Res<()> {
        if self.pcre && depth + 1 >= PCRE_DEPTH {
            return refuse(open, open + 1, "parentheses are too deeply nested");
        }
        Ok(())
    }

    fn enter(&mut self, stack: &mut Vec<Frame>, frame: &mut Frame, next: Frame) {
        stack.push(std::mem::replace(frame, next));
    }

    fn open(&mut self, stack: &mut Vec<Frame>, frame: &mut Frame) -> Res<()> {
        let open = self.at;
        if !self.pcre && stack.len() + 1 >= DEPTH {
            return refuse(open, open + 1, "groups nest too deep");
        }
        self.at += 1;
        if self.peek() != Some(b'?') {
            self.check_nest(stack.len(), open)?;
            let f = self.capture_frame(open, "")?;
            self.enter(stack, frame, f);
            return Ok(());
        }
        self.at += 1;
        let kind = self.peek();
        if self.pcre && kind == Some(b'#') {
            self.at += 1;
            while let Some(c) = self.peek() {
                self.at += 1;
                if c == b'\\' && self.at < self.b.len() {
                    self.at += 1;
                } else if c == b')' {
                    return Ok(());
                }
            }
            return refuse(open, self.at, "an unclosed inline comment `(?#...)`");
        }
        if is_flag(kind) || (!self.pcre && kind == Some(b'R')) {
            let next = self.inline_flags()?;
            if self.peek() == Some(b':') {
                self.check_nest(stack.len(), open)?;
                self.at += 1;
                let f = self.new_frame(open, FrameKind::Plain);
                self.enter(stack, frame, f);
            } else {
                self.at += 1;
            }
            self.flags = next;
            return Ok(());
        }
        self.check_nest(stack.len(), open)?;
        let simple = match kind {
            Some(b':') => Some(FrameKind::Plain),
            Some(b'=') if !self.pcre => {
                return refuse(
                    open,
                    self.at + 1,
                    "`(?=...)` is refused; only `(?!X)` with one symbol",
                );
            }
            Some(b'=') => Some(FrameKind::Look(LookKind::PosAhead)),
            Some(b'!') if self.pcre => Some(FrameKind::Look(LookKind::NegAhead)),
            Some(b'!') => Some(FrameKind::Not),
            Some(b'>') if self.pcre => Some(FrameKind::Atomic),
            Some(b'|') if self.pcre => Some(FrameKind::BranchReset {
                base: self.captures,
                max: self.captures,
            }),
            _ => None,
        };
        if let Some(k) = simple {
            self.at += 1;
            let f = self.new_frame(open, k);
            self.enter(stack, frame, f);
            return Ok(());
        }
        if kind == Some(b'<') {
            self.at += 1;
            let look = match self.peek() {
                Some(b'=') => Some(LookKind::PosBehind),
                Some(b'!') => Some(LookKind::NegBehind),
                _ => None,
            };
            if let Some(k) = look {
                if !self.pcre {
                    return refuse(open, self.at + 1, "lookbehind is refused");
                }
                self.at += 1;
                let f = self.new_frame(open, FrameKind::Look(k));
                self.enter(stack, frame, f);
                return Ok(());
            }
            let name = self.cap_name(open)?;
            let f = self.capture_frame(open, &name)?;
            self.enter(stack, frame, f);
            return Ok(());
        }
        if kind == Some(b'P') {
            self.at += 1;
            let k = self.peek();
            if self.pcre && k == Some(b'=') {
                self.at += 1;
                let start = self.at;
                while self.peek().is_some_and(|c| c != b')') {
                    self.at += 1;
                }
                if self.peek().is_none() || self.at == start {
                    return refuse(open, self.at, "named backreference needs `(?P=name)`");
                }
                let name = self.text[start..self.at].to_string();
                self.at += 1;
                let id = self.push_ref(0, name, open)?;
                let part = self.quantified(id, 0, &mut frame.repeat_depth)?;
                frame.alts.last_mut().unwrap().push(part);
                return Ok(());
            }
            if k != Some(b'<') {
                return refuse(
                    open,
                    self.at + 1,
                    if self.pcre {
                        "only `(?P<name>...)` and `(?P=name)` are supported here"
                    } else {
                        "only `(?P<name>...)` is supported here"
                    },
                );
            }
            self.at += 1;
            let name = self.cap_name(open)?;
            let f = self.capture_frame(open, &name)?;
            self.enter(stack, frame, f);
            return Ok(());
        }
        refuse(open, self.at + 1, "an unknown group prefix is refused")
    }

    fn cap_name(&mut self, open: usize) -> Res<String> {
        let start = self.at;
        while self.peek().is_some_and(|c| c != b'>') {
            self.at += 1;
        }
        if self.peek().is_none() {
            return refuse(open, self.at, "a capture group name needs `>`");
        }
        if self.at == start {
            return refuse(open, self.at + 1, "a capture group name may not be empty");
        }
        let name = &self.text[start..self.at];
        if self.pcre {
            let ok = name.bytes().enumerate().all(|(i, c)| {
                c.is_ascii_alphabetic() || c == b'_' || (i > 0 && c.is_ascii_digit())
            });
            if !ok {
                return refuse(
                    start,
                    self.at,
                    "a capture group name must match [A-Za-z_][A-Za-z0-9_]*",
                );
            }
        } else {
            let ok = name.chars().enumerate().all(|(i, c)| {
                if c.is_ascii() {
                    c == '_'
                        || c.is_ascii_alphabetic()
                        || (i > 0 && (c.is_ascii_digit() || matches!(c, '.' | '[' | ']')))
                } else {
                    c.is_alphabetic() || (i > 0 && c.is_numeric())
                }
            });
            if !ok {
                return refuse(start, self.at, "invalid capture group name");
            }
            if self.names.contains_key(name) {
                return refuse(start, self.at, "duplicate capture group name");
            }
        }
        let name = name.to_string();
        self.at += 1;
        Ok(name)
    }

    fn close(&mut self, stack: &mut Vec<Frame>, frame: Frame) -> Res<Frame> {
        let Some(mut parent) = stack.pop() else {
            return refuse(self.at, self.at + 1, "an unmatched `)`");
        };
        let (nested, outer, kind) = (frame.repeat_depth, frame.outer, frame.kind);
        let (top_alt, sym_unicode, open) = (frame.alts.len() > 1, frame.sym_unicode, frame.open);
        let body = self.frame_part(frame)?;
        self.at += 1;
        self.flags = outer;
        let wrapped = match kind {
            FrameKind::Plain => body,
            FrameKind::Not => {
                let Part::Sym(set) = self.parts[body] else {
                    return refuse(
                        open,
                        self.at,
                        "an assertion may name one class or scalar, no more",
                    );
                };
                self.part(Part::Not {
                    set,
                    unicode: sym_unicode,
                })?
            }
            FrameKind::BranchReset { max, .. } => {
                self.captures = self.captures.max(max);
                body
            }
            FrameKind::Capture(idx) => {
                let merged = match self.group_bodies[idx - 1] {
                    Some(prev) => self.part(Part::Choice(vec![prev, body]))?,
                    None => body,
                };
                self.group_bodies[idx - 1] = Some(merged);
                self.part(Part::Capture { idx, body })?
            }
            FrameKind::Atomic => self.part(Part::Atomic(body))?,
            FrameKind::Look(kind) => {
                if top_alt && matches!(kind, LookKind::PosBehind | LookKind::NegBehind) {
                    self.look_top_alts.push(body);
                }
                self.part(Part::Look { kind, body })?
            }
        };
        let part = self.quantified(wrapped, nested, &mut parent.repeat_depth)?;
        if kind == FrameKind::Plain && self.is_sym(part) {
            parent.sym_unicode = sym_unicode;
        }
        parent.alts.last_mut().unwrap().push(part);
        Ok(parent)
    }

    fn frame_part(&mut self, frame: Frame) -> Res<usize> {
        let mut choices = vec![];
        for kids in frame.alts {
            choices.push(match kids.len() {
                0 => self.part(Part::Nothing)?,
                1 => kids[0],
                _ => self.part(Part::Series(kids))?,
            });
        }
        if choices.len() == 1 {
            Ok(choices[0])
        } else {
            self.part(Part::Choice(choices))
        }
    }

    fn inline_flags(&mut self) -> Res<Flags> {
        let mut f = self.flags;
        let (mut negate, mut after_dash) = (false, false);
        let mut seen: Vec<u8> = vec![];
        loop {
            let b = self.peek();
            let at = self.at;
            let known = is_flag(b) || (!self.pcre && b == Some(b'R'));
            if !self.pcre && known && b != Some(b'-') {
                let c = b.unwrap();
                if seen.contains(&c) {
                    return refuse(at, at + 1, "duplicate flag");
                }
                seen.push(c);
            }
            let slot = match b {
                Some(b'i') => &mut f.icase,
                Some(b'u') => &mut f.unicode,
                Some(b's') => &mut f.dotall,
                Some(b'm') => &mut f.multiline,
                Some(b'R') if !self.pcre => &mut f.crlf,
                Some(b'x') => &mut f.extended,
                Some(b'U') => &mut f.swap_greed,
                Some(b'-') => {
                    if negate {
                        return refuse(at, at + 1, "flag negation `-` may appear only once");
                    }
                    negate = true;
                    self.at += 1;
                    continue;
                }
                Some(b':' | b')') => {
                    if negate && !after_dash {
                        return refuse(at - 1, at, "dangling flag negation `-`");
                    }
                    return Ok(f);
                }
                _ => {
                    return refuse(
                        at,
                        at + 1,
                        "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here",
                    );
                }
            };
            *slot = !negate;
            after_dash |= negate;
            self.at += 1;
        }
    }

    fn has_capture(&self, id: usize) -> bool {
        match &self.parts[id] {
            Part::Capture { .. } => true,
            Part::Series(k) | Part::Choice(k) => k.iter().any(|k| self.has_capture(*k)),
            Part::Repeat { body, .. } => self.has_capture(*body),
            _ => false,
        }
    }

    fn quantified(&mut self, atom: usize, nested: usize, deepest: &mut usize) -> Res<usize> {
        let (mut depth, mut cur) = (nested, atom);
        loop {
            if self.pcre {
                self.skip_ws_and_quotes();
            } else {
                self.skip_ws();
            }
            let (min, max) = match self.peek() {
                Some(b'?') => (0, 1),
                Some(b'*') => (0, INF),
                Some(b'+') => (1, INF),
                Some(b'{') if !self.pcre || is_brace_quant(self.b, self.at) => {
                    let r = if self.pcre {
                        self.pcre_bounds()?
                    } else {
                        self.bounds()?
                    };
                    self.at -= 1;
                    r
                }
                _ => break,
            };
            self.at += 1;
            self.skip_ws();
            if !self.pcre && depth >= REPEAT_DEPTH {
                return refuse(self.at - 1, self.at, "repetitions nest too deep");
            }
            depth += 1;
            let possessive = self.pcre && self.peek() == Some(b'+');
            let qmark = self.peek() == Some(b'?');
            if possessive || qmark {
                self.at += 1;
            }
            let lazy = !possessive && (qmark != self.flags.swap_greed);
            if self.pcre {
                self.skip_ws_and_quotes();
                let again = match self.peek() {
                    Some(b'*' | b'+' | b'?') => true,
                    Some(b'{') => is_brace_quant(self.b, self.at),
                    _ => false,
                };
                if again {
                    return refuse(
                        self.at,
                        self.at + 1,
                        "quantifier does not follow a repeatable item",
                    );
                }
                return self.part(Part::Repeat {
                    body: cur,
                    min,
                    max,
                    possessive,
                    lazy,
                });
            }
            if matches!(self.parts[cur], Part::Nothing) {
                continue;
            }
            if min == max
                && min != INF
                && let Part::Repeat {
                    body,
                    min: imin,
                    max: imax,
                    lazy: ilazy,
                    ..
                } = self.parts[cur]
                && imin == imax
                && imin != INF
                && !self.has_capture(body)
            {
                let n = imin.saturating_mul(min);
                cur = self.part(Part::Repeat {
                    body,
                    min: n,
                    max: n,
                    possessive: false,
                    lazy: lazy || ilazy,
                })?;
                continue;
            }
            cur = self.part(Part::Repeat {
                body: cur,
                min,
                max,
                possessive: false,
                lazy,
            })?;
        }
        *deepest = (*deepest).max(depth);
        Ok(cur)
    }

    fn bound_space(&mut self) {
        self.skip_ws();
        while self.at < self.b.len() && self.char_at(self.at).is_whitespace() {
            self.at += self.char_at(self.at).len_utf8();
        }
    }

    /// Reads `{m}`, `{m,}` or `{m,n}`, leaving the cursor after `}`.
    fn bounds(&mut self) -> Res<(u64, u64)> {
        let from = self.at;
        const NEEDS: &str = "a repetition bound needs a number";
        self.at += 1;
        self.bound_space();
        let low = self.at;
        let min = self.decimal()?;
        let has_min = self.at > low;
        self.bound_space();
        match self.peek() {
            Some(b'}') => {
                if !has_min {
                    return refuse(from, self.at + 1, NEEDS);
                }
                self.at += 1;
                Ok((min, min))
            }
            Some(b',') => {
                if !has_min {
                    return refuse(from, self.at + 1, NEEDS);
                }
                self.at += 1;
                self.skip_ws();
                let mut max = INF;
                if self.peek() != Some(b'}') {
                    self.bound_space();
                    let start = self.at;
                    max = self.decimal()?;
                    if start == self.at {
                        return refuse(from, self.at, NEEDS);
                    }
                    self.bound_space();
                }
                if self.peek() != Some(b'}') {
                    return refuse(from, self.at, "a repetition bound needs `}`");
                }
                self.at += 1;
                if max < min {
                    return refuse(from, self.at, "a repetition bound ends before it starts");
                }
                Ok((min, max))
            }
            _ => refuse(from, self.at, "a repetition bound needs `}`"),
        }
    }

    fn pcre_bounds(&mut self) -> Res<(u64, u64)> {
        let from = self.at;
        const BIG: &str = "number too big in {} quantifier";
        self.at += 1;
        let low = self.at;
        let m = self.decimal()?;
        let has_min = self.at > low;
        if has_min && m > PCRE_MAX_REPEAT {
            return refuse(from, self.at + 1, BIG);
        }
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok((m, m));
        }
        self.at += 1;
        let min = if has_min { m } else { 0 };
        let mut max = INF;
        if self.peek() != Some(b'}') {
            max = self.decimal()?;
            if max > PCRE_MAX_REPEAT {
                return refuse(from, self.at + 1, BIG);
            }
        }
        self.at += 1;
        if max < min {
            return refuse(from, self.at, "a repetition bound ends before it starts");
        }
        Ok((min, max))
    }

    fn decimal(&mut self) -> Res<u64> {
        let from = self.at;
        let mut v: u64 = 0;
        while let Some(d) = self.peek().filter(u8::is_ascii_digit) {
            v = v * 10 + u64::from(d - b'0');
            if v > u64::from(u32::MAX) {
                return refuse(from, self.at + 1, "number too big in {} quantifier");
            }
            self.at += 1;
            self.token_gap();
        }
        Ok(v)
    }

    fn atom(&mut self) -> Res<usize> {
        let from = self.at;
        let Some(b) = self.peek() else {
            return refuse(from, from, "the pattern ends where an atom belongs");
        };
        match b {
            b'[' => {
                let s = self.class(0)?;
                self.symbol(s)
            }
            b'.' => {
                self.at += 1;
                let s = if self.flags.dotall {
                    self.negate(&Set::default())
                } else if self.flags.crlf {
                    self.negate(&Set(vec![(10, 11), (13, 14)]))
                } else {
                    self.negate(&Set::one(10))
                };
                self.symbol(s)
            }
            b'^' | b'$' => {
                self.at += 1;
                let crlf = self.flags.crlf;
                self.part(match (b, self.flags.multiline) {
                    (b'^', true) => Part::LineStart(crlf),
                    (_, true) => Part::LineEnd(crlf),
                    (b'^', false) => Part::AtStart,
                    _ if self.pcre => Part::EndTextOptNl(crlf),
                    _ => Part::AtEnd,
                })
            }
            b'\\' => {
                match self.peek_at(1) {
                    Some(b'A') => {
                        self.at += 2;
                        return self.part(Part::AtStart);
                    }
                    Some(b'z') => {
                        self.at += 2;
                        return self.part(Part::AtEnd);
                    }
                    Some(c @ (b'b' | b'B' | b'<' | b'>')) => {
                        self.at += 2;
                        return self.word_bound(c);
                    }
                    _ => {}
                }
                let item = self.escape(true)?;
                self.symbol(item.set)
            }
            b'*' | b'+' | b'?' => refuse(
                from,
                from + 1,
                "a repetition has nothing before it to repeat",
            ),
            b'{' if !self.pcre || is_brace_quant(self.b, from) => refuse(
                from,
                from + 1,
                "a repetition bound has nothing before it to repeat",
            ),
            _ => {
                let c = self.char_at(from);
                self.at += c.len_utf8();
                if !self.pcre {
                    self.note_scalar(c as u32);
                    self.note(from, c as u32);
                }
                let s = self.folded(Set::one(c as u32));
                self.symbol(s)
            }
        }
    }

    fn word_bound(&mut self, c: u8) -> Res<usize> {
        let ws = self.word();
        let set = self.set_id(ws)?;
        let mut kind = match c {
            b'b' => Bound::Boundary,
            b'B' => Bound::NotBoundary,
            b'<' => Bound::Start,
            _ => Bound::End,
        };
        if c == b'b' && !self.pcre {
            for (name, k) in [
                ("{start}", Bound::Start),
                ("{end}", Bound::End),
                ("{start-half}", Bound::StartHalf),
                ("{end-half}", Bound::EndHalf),
            ] {
                if self.text[self.at..].starts_with(name) {
                    kind = k;
                    self.at += name.len();
                    break;
                }
            }
        }
        self.part(Part::WordBound {
            set,
            unicode: self.flags.unicode,
            kind,
        })
    }

    fn property_name(&mut self, from: usize) -> Res<String> {
        self.token_gap();
        if let Some(b) = self.peek().filter(u8::is_ascii_alphabetic) {
            self.at += 1;
            return Ok((b as char).to_string());
        }
        if self.peek() != Some(b'{') {
            return refuse(from, self.at, "a property is a single letter or `{name}`");
        }
        self.at += 1;
        let mut name = String::new();
        while self.at < self.b.len() {
            self.token_gap();
            if self.at >= self.b.len() {
                break;
            }
            let c = self.char_at(self.at);
            self.at += c.len_utf8();
            if c == '}' {
                return Ok(name);
            }
            name.push(c);
        }
        refuse(from, self.at, "a property needs `}`")
    }

    fn property(&mut self, from: usize, upper: bool) -> Res<Item> {
        const UNKNOWN: &str = "no Unicode property or script is called that";
        let raw = self.property_name(from)?;
        let (inner_neg, body) = match raw.strip_prefix('^') {
            Some(r) => (true, r),
            None => (false, raw.as_str()),
        };
        let (not_eq, name) = match body.split_once("!=") {
            Some((k, v)) => (true, format!("{k}={v}")),
            None => (false, body.to_string()),
        };
        let prop = if self.pcre {
            name.clone()
        } else {
            name[is_prefix_len(&name)..].to_string()
        };
        let neg = (upper != inner_neg) != not_eq;
        if !self.flags.unicode {
            return refuse(
                from,
                self.at,
                "Unicode property escape is not allowed under `(?-u)`",
            );
        }
        let norm = normalize_name(&prop);
        let set = if self.pcre {
            match pcre_gc(&prop).as_deref() {
                Some("Lc" | "L&") => sets::property("LC"),
                Some("Cs") => Some(Set::range(0xD800, 0xE000)),
                Some(gc) => sets::property(gc),
                None if norm.len() <= 2 => None,
                None if prop.contains(['=', ':']) => sets::property(&prop.replacen(':', "=", 1))
                    .filter(|_| {
                        ["sc", "script", "scx", "scriptextensions"].contains(
                            &normalize_name(prop.split(['=', ':']).next().unwrap_or("")).as_str(),
                        )
                    }),
                None => sets::property(&format!("scx={prop}"))
                    .or_else(|| sets::property(&prop).filter(|_| !is_long_gc(&norm))),
            }
        } else if norm == "l&" {
            sets::property("LC")
        } else {
            sets::property(&prop)
        };
        let Some(set) = set else {
            return refuse(from, self.at, UNKNOWN);
        };
        if !self.flags.icase {
            let tail = norm.rsplit(['=', ':']).next().unwrap_or("");
            if [
                "lu",
                "uppercaseletter",
                "lt",
                "titlecaseletter",
                "uppercase",
                "upper",
            ]
            .contains(&tail)
            {
                self.has_upper = true;
            }
        }
        let set = self.folded(set);
        Ok(Item {
            set: if neg { set.complement() } else { set },
            scalar: false,
        })
    }

    /// Reads an escape at the cursor. `fold` is false inside a class, whose items fold later.
    fn escape(&mut self, fold: bool) -> Res<Item> {
        let from = self.at;
        self.at += 1;
        let Some(b) = self.peek() else {
            return refuse(from, self.b.len(), "an unknown escape");
        };
        self.at += 1;
        let class = |set| Ok(Item { set, scalar: false });
        match b {
            b'p' | b'P' => return self.property(from, b == b'P'),
            b'h' | b'H' | b'v' | b'V' if self.pcre => {
                let u = self.flags.unicode;
                let s = if matches!(b, b'h' | b'H') {
                    sets::pcre_hspace(u)
                } else {
                    sets::pcre_vspace(u)
                };
                return class(if matches!(b, b'H' | b'V') {
                    self.negate(&s)
                } else {
                    s
                });
            }
            b's' | b'S' | b'd' | b'D' | b'w' | b'W' => {
                let s = match (b.to_ascii_lowercase(), self.flags.unicode) {
                    (b'w', _) => self.word(),
                    (b's', true) => self.table(r"\s"),
                    (b's', false) => sets::ascii_space(),
                    (_, true) => self.table(r"\d"),
                    _ => Set::range(48, 58),
                };
                return class(if b.is_ascii_uppercase() {
                    self.negate(&s)
                } else {
                    s
                });
            }
            b'b' | b'B' | b'A' | b'z' | b'Z' | b'y' | b'Y' => return self.refused_escape(from),
            b'<' | b'>' if !self.pcre => return self.refused_escape(from),
            b'0'..=b'9' if self.pcre && !fold => {
                let mut v = u32::from(b);
                if b <= b'7' {
                    let (next, o) = octal(self.b, from + 1);
                    self.at = next;
                    v = o;
                }
                let c = self.octal_code(v, from)?;
                self.note_scalar(c);
                if !self.in_neg_class {
                    self.note(from, v);
                }
                return Ok(Item {
                    set: Set::one(c),
                    scalar: true,
                });
            }
            _ => {}
        }
        let c = self.escape_scalar(b)?;
        self.note_scalar(c);
        if !self.in_neg_class {
            self.note(from, c);
        }
        let set = Set::one(c);
        Ok(Item {
            set: if fold { self.folded(set) } else { set },
            scalar: true,
        })
    }

    fn refused_escape(&self, from: usize) -> Res<Item> {
        refuse(
            from,
            self.at,
            "this escape is refused; only classes, `$` and `(?!X)` are read",
        )
    }

    fn octal_code(&self, v: u32, from: usize) -> Res<u32> {
        if !self.flags.unicode && v > 255 {
            return refuse(from, self.at, "octal escape value is greater than 0xFF");
        }
        Ok(self.raw_code(v))
    }

    fn raw_code(&self, v: u32) -> u32 {
        if self.bytes_mode() && v >= 128 {
            RAW_BASE + v - 128
        } else {
            v
        }
    }

    fn escape_scalar(&mut self, b: u8) -> Res<u32> {
        Ok(match b {
            b'a' => 7,
            b'n' => 10,
            b'r' => 13,
            b't' => 9,
            b'f' => 12,
            b'v' => 11,
            b'0' => 0,
            b'x' | b'u' | b'U' => return self.hex(b),
            _ if b < 128 && !b.is_ascii_alphanumeric() => u32::from(b),
            _ => return refuse(self.at - 2, self.at, "an unknown escape"),
        })
    }

    fn hex(&mut self, kind: u8) -> Res<u32> {
        const PAST: &str = "hex escape names a scalar past U+10FFFF";
        self.token_gap();
        let braced = self.peek() == Some(b'{') && (kind != b'U' || !self.pcre);
        let width = match kind {
            b'x' => 2,
            b'u' => 4,
            _ => 8,
        };
        if braced {
            self.at += 1;
        }
        let start = self.at;
        let (mut n, mut v) = (0, 0u32);
        while braced || n < width {
            self.token_gap();
            let Some(d) = self.peek().and_then(|c| (c as char).to_digit(16)) else {
                break;
            };
            if v > 0x10_FFFF / 16 {
                return refuse(start, self.at + 1, PAST);
            }
            v = v * 16 + d;
            n += 1;
            self.at += 1;
        }
        if braced {
            if n == 0 || self.peek() != Some(b'}') {
                return refuse(
                    start,
                    self.at + 1,
                    "braced hex escape needs one or more hexadecimal digits",
                );
            }
            self.at += 1;
        } else if n != width {
            return refuse(
                start,
                self.at + 1,
                format!("hex escape needs {width} hexadecimal digits"),
            );
        }
        if kind == b'x' && self.bytes_mode() && (self.pcre || !braced) {
            if v >= 256 {
                return refuse(
                    start,
                    self.at,
                    "a byte-mode `\\x` escape names a value past 0xFF",
                );
            }
            return Ok(self.raw_code(v));
        }
        if v > 0x10_FFFF {
            return refuse(start, self.at, PAST);
        }
        if (0xD800..0xE000).contains(&v) {
            return refuse(start, self.at, "hex escape names a UTF-16 surrogate");
        }
        Ok(v)
    }

    fn class_gap(&mut self) {
        if !self.pcre {
            self.skip_ws();
            return;
        }
        while self.peek() == Some(b'\\') {
            match self.peek_at(1) {
                Some(b'Q') if !self.in_quote => self.in_quote = true,
                Some(b'E') => self.in_quote = false,
                _ => break,
            }
            self.at += 2;
        }
    }

    fn class(&mut self, depth: usize) -> Res<Set> {
        let prev_neg = self.in_neg_class;
        let r = self.class_inner(depth);
        self.in_neg_class = prev_neg;
        if r.is_err() {
            self.in_quote = false;
        }
        r
    }

    fn class_inner(&mut self, depth: usize) -> Res<Set> {
        const RANGE: &str = "a class range needs one scalar on each side, in order";
        if depth >= DEPTH {
            return refuse(self.at, self.at + 1, "character classes nest too deep");
        }
        let open = self.at;
        self.at += 1;
        self.token_gap();
        let negated = self.peek() == Some(b'^');
        if negated {
            self.at += 1;
            self.token_gap();
        }
        let prev = (self.nl, self.cr, self.nul);
        self.in_neg_class |= negated;
        let mut acc = Set::default();
        let mut op = 0u8;
        let mut cur: Vec<(u32, u32)> = vec![];
        let mut first_item = true;
        let apply = |op: u8, acc: &Set, cur: &[(u32, u32)]| {
            let cur = Set::from_ranges(cur);
            match op {
                b'&' => acc.intersect(&cur),
                b'-' => acc.difference(&cur),
                b'~' => acc.difference(&cur).union(&cur.difference(acc)),
                _ => cur,
            }
        };
        while !self.pcre && self.peek() == Some(b'-') {
            self.at += 1;
            self.token_gap();
            cur.push((45, 46));
            first_item = false;
        }
        loop {
            self.class_gap();
            let Some(b) = self.peek() else {
                return refuse(open, self.at, "an unclosed character class");
            };
            if !self.in_quote && b == b']' && !first_item {
                break;
            }
            if !self.pcre && matches!(b, b'&' | b'-' | b'~') && self.peek_at(1) == Some(b) {
                acc = apply(op, &acc, &cur);
                cur.clear();
                op = b;
                self.at += 2;
                first_item = false;
                continue;
            }
            let first = self.class_item(depth)?;
            first_item = false;
            self.class_gap();
            let dash = self.at;
            if !self.in_quote
                && (first.scalar || (!self.pcre && b == b'\\'))
                && self.peek() == Some(b'-')
                && self.at + 1 < self.b.len()
            {
                self.at += 1;
                self.token_gap();
                let after = self.peek();
                let endpoint = self.at;
                self.at = dash;
                if after.is_some_and(|c| c != b']' && (self.pcre || c != b'-')) {
                    if !first.scalar {
                        return refuse(dash, dash + 1, RANGE);
                    }
                    self.at = endpoint;
                    self.class_gap();
                    if self.at == self.b.len() {
                        return refuse(open, self.at, "an unclosed character class");
                    }
                    if !self.in_quote && self.peek() == Some(b']') {
                        cur.extend(self.folded(first.set).0);
                        cur.push((45, 46));
                        continue;
                    }
                    let second = self.class_item(depth)?;
                    let (lo, hi) = (first.set.0[0].0, second.set.0.first().map_or(0, |r| r.0));
                    if !self.in_neg_class
                        && second.scalar
                        && self.cr.is_none()
                        && (lo..=hi).contains(&13)
                    {
                        self.cr = Some(dash);
                    }
                    if !second.scalar || hi < lo {
                        return refuse(dash, self.at, RANGE);
                    }
                    let set = if self.bytes_mode() && hi >= RAW_BASE && lo < 128 {
                        Set(vec![(lo, 128), (RAW_BASE, hi + 1)])
                    } else {
                        Set::range(lo, hi + 1)
                    };
                    cur.extend(self.folded(set).0);
                    continue;
                }
            }
            if first.scalar {
                cur.extend(self.folded(first.set).0);
            } else {
                cur.extend(first.set.0);
            }
        }
        self.at += 1;
        let res = apply(op, &acc, &cur);
        let set = if negated { self.negate(&res) } else { res };
        if !set.contains(10) {
            self.nl = prev.0;
        }
        if !set.contains(13) {
            self.cr = prev.1;
        }
        if set.single() != Some(0) {
            self.nul = prev.2;
        }
        Ok(set)
    }

    fn class_item(&mut self, depth: usize) -> Res<Item> {
        const BYTE: &str = "Unicode scalar is not allowed in byte class under `(?-u)`";
        let at = self.at;
        if !self.in_quote && self.peek() == Some(b'[') {
            if let Some(set) = self.try_posix()? {
                return Ok(Item { set, scalar: false });
            }
            if !self.pcre {
                let set = self.class(depth + 1)?;
                return Ok(Item { set, scalar: false });
            }
        } else if !self.in_quote && self.peek() == Some(b'\\') {
            let item = self.escape(false)?;
            if self.bytes_mode()
                && item.scalar
                && item
                    .set
                    .0
                    .first()
                    .is_some_and(|r| (128..RAW_BASE).contains(&r.0))
            {
                return refuse(at, self.at, BYTE);
            }
            return Ok(item);
        }
        let c = self.char_at(at);
        self.at += c.len_utf8();
        if self.bytes_mode() && !c.is_ascii() {
            return refuse(at, self.at, BYTE);
        }
        self.note_scalar(c as u32);
        if !self.in_neg_class {
            self.note(at, c as u32);
        }
        Ok(Item {
            set: Set::one(c as u32),
            scalar: true,
        })
    }

    fn try_posix(&mut self) -> Res<Option<Set>> {
        let start = self.at;
        if self.peek_at(1) != Some(b':') {
            return Ok(None);
        }
        let mut j = start + 2;
        let neg = self.b.get(j) == Some(&b'^');
        if neg {
            j += 1;
        }
        let name_at = j;
        while self
            .b
            .get(j)
            .is_some_and(|c| !matches!(c, b':' | b']' | b'[' | b'\n'))
        {
            j += 1;
        }
        if self.b.get(j) != Some(&b':') || self.b.get(j + 1) != Some(&b']') {
            return Ok(None);
        }
        let name = &self.b[name_at..j];
        let base = if self.flags.unicode && self.pcre {
            sets::posix_ucp(name)
        } else {
            sets::posix(name)
        };
        let Some(base) = base else {
            return refuse(start, j + 2, "unknown POSIX character class");
        };
        self.at = j + 2;
        if !self.flags.icase && name == b"upper" {
            self.has_upper = true;
        }
        let folded = self.folded(base);
        Ok(Some(if neg { self.negate(&folded) } else { folded }))
    }

    // PCRE2-only syntax.

    fn skip_ws_and_quotes(&mut self) {
        loop {
            self.skip_ws();
            let rest = &self.b[self.at..];
            if rest.starts_with(b"\\E") {
                self.at += 2;
            } else if rest.starts_with(b"\\Q\\E") {
                self.at += 4;
            } else if rest == b"\\Q" {
                self.at += 2;
            } else {
                return;
            }
        }
    }

    fn quote(&mut self, frame: &mut Frame) -> Res<()> {
        let end_only = self.peek_at(1) == Some(b'E');
        self.at += 2;
        if end_only {
            return Ok(());
        }
        let mut last = None;
        while self.at < self.b.len() {
            if self.b[self.at..].starts_with(b"\\E") {
                self.at += 2;
                break;
            }
            if let Some(prev) = last {
                frame.alts.last_mut().unwrap().push(prev);
            }
            let c = self.char_at(self.at);
            self.at += c.len_utf8();
            let s = self.folded(Set::one(c as u32));
            last = Some(self.symbol(s)?);
        }
        if let Some(id) = last {
            let part = self.quantified(id, 0, &mut frame.repeat_depth)?;
            frame.alts.last_mut().unwrap().push(part);
        }
        Ok(())
    }

    fn push_ref(&mut self, idx: usize, name: String, from: usize) -> Res<usize> {
        let node = self.part(Part::Backref {
            idx,
            icase: self.flags.icase,
            unicode: self.flags.unicode,
        })?;
        self.refs.push(RefCheck {
            node,
            idx,
            name,
            from,
            to: self.at,
        });
        Ok(node)
    }

    fn validate_refs(&mut self) -> Res<()> {
        for r in std::mem::take(&mut self.refs) {
            let mut idx = r.idx;
            if idx == 0 {
                idx = *self.names.get(&r.name).ok_or_else(|| Refused {
                    from: r.from,
                    to: r.to,
                    why: "backreference to unknown capture group name".into(),
                })?;
            } else if idx > self.captures {
                return refuse(r.from, r.to, "backreference to non-existent capture group");
            }
            if let Part::Backref { idx: slot, .. } = &mut self.parts[r.node] {
                *slot = idx;
            }
        }
        Ok(())
    }

    fn octal_part(&mut self, v: u32, from: usize) -> Res<usize> {
        let c = self.octal_code(v, from)?;
        let s = self.folded(Set::one(c));
        self.symbol(s)
    }

    /// A run of digits capped at 65535: the value and whether it overflowed.
    fn group_number(&self, mut k: usize) -> (usize, usize, bool) {
        let (mut n, mut over) = (0, false);
        while let Some(d) = self.b.get(k).filter(|c| c.is_ascii_digit()) {
            let next = n * 10 + usize::from(d - b'0');
            if over || next > 65535 {
                over = true;
            } else {
                n = next;
            }
            k += 1;
        }
        (k, n, over)
    }

    fn pcre_backslash(&mut self, in_look: bool) -> Res<usize> {
        let from = self.at;
        let simple = match self.peek_at(1) {
            Some(b'A') => Some(Part::AtStart),
            Some(b'z') => Some(Part::AtEnd),
            Some(b'Z') => Some(Part::EndTextOptNl(self.flags.crlf)),
            Some(b'G') => Some(Part::StartSearch),
            Some(b'X') => Some(Part::Grapheme {
                raw: !self.flags.unicode,
            }),
            Some(b'K') => {
                if in_look {
                    return refuse(from, from + 2, "\\K is not allowed in lookarounds");
                }
                Some(Part::ResetStart)
            }
            _ => None,
        };
        if let Some(p) = simple {
            self.at += 2;
            return self.part(p);
        }
        match self.peek_at(1) {
            Some(b'R') => {
                self.at += 2;
                let cr = self.symbol(Set::one(13))?;
                let lf = self.symbol(Set::one(10))?;
                let crlf = self.part(Part::Series(vec![cr, lf]))?;
                let vs = self.symbol(sets::pcre_vspace(self.flags.unicode))?;
                let alt = self.part(Part::Choice(vec![crlf, vs]))?;
                return self.part(Part::Atomic(alt));
            }
            Some(c @ (b'b' | b'B')) => {
                self.at += 2;
                return self.word_bound(c);
            }
            Some(b'0') => {
                let (next, v) = octal(self.b, from + 1);
                self.at = next;
                return self.octal_part(v, from);
            }
            Some(d @ b'1'..=b'9') => {
                let (k, n, over) = self.group_number(from + 1);
                if (n < 10 && !over) || d >= b'8' || (!over && n <= self.captures) {
                    if over {
                        return refuse(from, k, "subpattern number is too big");
                    }
                    self.at = k;
                    return self.push_ref(n, String::new(), from);
                }
                let (next, v) = octal(self.b, from + 1);
                self.at = next;
                return self.octal_part(v, from);
            }
            Some(b'g') => {
                if let Some(r) = self.g_ref(from)? {
                    return Ok(r);
                }
            }
            Some(b'k') => {
                let close = match self.peek_at(2) {
                    Some(b'<') => Some(b'>'),
                    Some(b'\'') => Some(b'\''),
                    Some(b'{') => Some(b'}'),
                    _ => None,
                };
                if let Some(close) = close {
                    self.at += 3;
                    let start = self.at;
                    while self.peek().is_some_and(|c| c != close) {
                        self.at += 1;
                    }
                    if self.peek().is_none() || self.at == start {
                        return refuse(
                            from,
                            self.at,
                            "named backreference needs `\\k<name>` or `\\k'name'`",
                        );
                    }
                    let name = self.text[start..self.at].to_string();
                    self.at += 1;
                    return self.push_ref(0, name, from);
                }
            }
            _ => {}
        }
        let item = self.escape(true)?;
        self.symbol(item.set)
    }

    fn g_ref(&mut self, from: usize) -> Res<Option<usize>> {
        const NUM_OR_NAME: &str = "a `\\g` backreference needs a group number or name";
        const NONZERO: &str = "a `\\g` backreference needs a nonzero group number";
        let Some(g0) = self.peek_at(2) else {
            return Ok(None);
        };
        if matches!(g0, b'<' | b'\'') {
            return refuse(
                from,
                from + 3,
                "subroutine calls (`\\g<...>` / `\\g'...'`) are not supported",
            );
        }
        if !(g0.is_ascii_digit() || matches!(g0, b'+' | b'-' | b'{')) {
            return Ok(None);
        }
        self.at += 2;
        let braced = g0 == b'{';
        if braced {
            self.at += 1;
        }
        let sign = self.peek().filter(|c| matches!(c, b'+' | b'-'));
        if sign.is_some() {
            self.at += 1;
        }
        if sign.is_some() || self.peek().is_some_and(|c| c.is_ascii_digit()) {
            let start = self.at;
            let (k, num, over) = self.group_number(start);
            self.at = k;
            if k == start {
                return refuse(from, k, NUM_OR_NAME);
            }
            if over {
                return refuse(from, k, "subpattern number is too big");
            }
            if braced {
                if self.peek() != Some(b'}') {
                    return refuse(
                        from,
                        self.at,
                        "a `\\g` backreference needs a closing delimiter",
                    );
                }
                self.at += 1;
            }
            if num == 0 {
                return refuse(from, self.at, NONZERO);
            }
            let idx = match sign {
                Some(b'-') if num > self.captures => {
                    return refuse(from, self.at, "backreference to non-existent capture group");
                }
                Some(b'-') => self.captures + 1 - num,
                Some(_) => self.captures + num,
                None => num,
            };
            if idx > 65535 {
                return refuse(from, self.at, NONZERO);
            }
            return self.push_ref(idx, String::new(), from).map(Some);
        }
        if !braced {
            return refuse(from, self.at, NUM_OR_NAME);
        }
        let start = self.at;
        while self.peek().is_some_and(|c| c != b'}') {
            self.at += 1;
        }
        if self.peek().is_none() || self.at == start {
            return refuse(from, self.at, NUM_OR_NAME);
        }
        let name = self.text[start..self.at].to_string();
        self.at += 1;
        self.push_ref(0, name, from).map(Some)
    }
}

/// Long general category names, which PCRE2 does not accept.
fn is_long_gc(norm: &str) -> bool {
    norm.ends_with("letter")
        || norm.ends_with("mark")
        || norm.ends_with("number")
        || norm.ends_with("punctuation")
        || norm.ends_with("symbol")
        || norm.ends_with("separator")
        || [
            "punct",
            "digit",
            "other",
            "control",
            "cntrl",
            "format",
            "surrogate",
            "privateuse",
            "unassigned",
        ]
        .contains(&norm)
}
