//! Line classification of one file.
//!
//! [`count`] walks the bytes once with a [`Cursor`] whose [`Phase`] says what it is inside. The
//! rules, including where they give up on real grammars, are those of the pinned Blood version.
mod find;
mod js;
mod markup;
mod yaml;

use crate::lang::flag::*;
use crate::lang::{Block, Line, Spec};
use find::Needles;
use markup::Markup;
use memchr::{memchr, memchr2, memchr3};
use yaml::Node;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Counts {
    pub files: u64,
    pub lines: u64,
    pub blanks: u64,
    pub comments: u64,
    pub code: u64,
    pub bytes: u64,
}

impl Counts {
    pub fn add(&mut self, o: &Counts) {
        self.files += o.files;
        self.lines += o.lines;
        self.blanks += o.blanks;
        self.comments += o.comments;
        self.code += o.code;
        self.bytes += o.bytes;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Str {
    Double,
    Single,
    Backtick,
    TripleDouble,
    TripleSingle,
    /// `"` followed by this many `#`.
    RawHash(usize),
    RawTriple(usize),
    /// `)`, the delimiter at this range of the input, `"`.
    CppRaw(usize, usize),
    /// `]`, this many `=`, `]`.
    LuaLong(usize),
}

/// What the cursor is inside. Line comments never outlive one step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Code,
    Block { depth: u32 },
    Str(Str),
    Regex { in_class: bool },
}

/// What the current line has shown so far. Code wins over a comment on the same line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Start,
    Blank,
    Comment,
    Code,
}

struct Cursor<'a> {
    d: &'a [u8],
    spec: Spec,
    i: usize,
    /// Look-behind for identifiers stops here: the first token of the line.
    line_lo: usize,
    /// Look-behind for raw string prefixes stops here: the end of the last string or comment.
    seg_lo: usize,
    phase: Phase,
    kind: Kind,
    markup: Markup,
    node: Node,
    /// Open `[` and `{` in YAML.
    flow: u32,
    /// `=` signs in the opener of a Lua block comment.
    lua_level: usize,
    js: js::State,
    code: u64,
    comments: u64,
    blanks: u64,
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | 11 | 12)
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The files and bytes always count; `None` for a binary file, which holds a NUL byte.
pub fn count(d: &[u8], spec: Spec) -> Option<Counts> {
    if memchr(0, d).is_some() {
        return None;
    }
    let bytes = d.len() as u64;
    let d = d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d);
    let mut k = Cursor {
        d,
        spec,
        i: 0,
        line_lo: 0,
        seg_lo: 0,
        phase: Phase::Code,
        kind: Kind::Start,
        markup: Markup::Text,
        node: Node::LineStart,
        flow: 0,
        lua_level: 0,
        js: js::State::new(),
        code: 0,
        comments: 0,
        blanks: 0,
    };
    k.run();
    Some(Counts {
        files: 1,
        lines: k.code + k.comments + k.blanks,
        blanks: k.blanks,
        comments: k.comments,
        code: k.code,
        bytes,
    })
}

impl Cursor<'_> {
    fn has(&self, f: u32) -> bool {
        self.spec.flags & f != 0
    }

    fn run(&mut self) {
        let needles = self.code_needles();
        let js = self.has(JS_REGEX) && js::needs_grammar(self.d);
        while self.i < self.d.len() {
            match self.phase {
                Phase::Code if needles.is_none() => self.plain(),
                Phase::Code if js => self.js_code(),
                Phase::Code if self.has(YAML) => self.yaml_code(),
                Phase::Code => self.generic_code(needles.as_ref()),
                Phase::Str(s) => self.string(s),
                Phase::Block { depth } => self.block(depth),
                Phase::Regex { in_class } => self.regex(in_class),
            }
        }
        if self.kind != Kind::Start {
            self.tally();
        }
    }

    fn tally(&mut self) {
        match self.kind {
            Kind::Code => self.code += 1,
            Kind::Comment => self.comments += 1,
            Kind::Start | Kind::Blank => self.blanks += 1,
        }
        self.kind = Kind::Start;
    }

    /// Counts the line that ends at `nl`.
    fn newline(&mut self, nl: usize) {
        self.tally();
        self.node = Node::LineStart;
        self.i = nl + 1;
        self.line_lo = self.i;
        self.seg_lo = self.i;
    }

    fn mark_comment(&mut self) {
        if self.kind != Kind::Code {
            self.kind = Kind::Comment;
        }
    }

    /// Skips to the end of the line.
    fn rest_of_line(&mut self, from: usize) {
        match memchr(b'\n', &self.d[from..]) {
            Some(n) => self.newline(from + n),
            None => self.i = self.d.len(),
        }
    }

    fn has_text(&self, from: usize, to: usize) -> bool {
        self.d[from..to].iter().any(|b| !is_ws(*b))
    }

    /// The byte before `at` on this line, or a space at its first token.
    fn before(&self, at: usize) -> u8 {
        if at > self.line_lo {
            self.d[at - 1]
        } else {
            b' '
        }
    }

    fn at(&self, i: usize) -> Option<u8> {
        self.d.get(i).copied()
    }

    /// Languages without comments: a line is blank or code.
    fn plain(&mut self) {
        let end = memchr(b'\n', &self.d[self.i..]).map_or(self.d.len(), |n| self.i + n);
        self.kind = if self.has_text(self.i, end) {
            Kind::Code
        } else {
            Kind::Blank
        };
        if end < self.d.len() {
            self.newline(end);
        } else {
            self.i = end;
        }
    }

    fn line_lead(&self) -> u8 {
        match self.spec.line {
            Line::None => 0,
            Line::Slash => b'/',
            Line::Hash => b'#',
            Line::Dash => b'-',
            Line::Semi => b';',
            Line::Percent => b'%',
        }
    }

    /// First bytes of the block comment's opener and closer.
    fn block_leads(&self) -> (u8, u8) {
        match self.spec.block {
            Block::None => (0, 0),
            Block::SlashStar => (b'/', b'*'),
            Block::Html => (b'<', b'-'),
            Block::BraceDash => (b'{', b'-'),
            Block::ParenStar => (b'(', b'*'),
            Block::Lua => (b'-', b']'),
        }
    }

    /// The bytes that can mean something in code, or `None` in a language without comments.
    fn code_needles(&self) -> Option<Needles> {
        let (open, _) = self.block_leads();
        let line = self.line_lead();
        let lead = if line != 0 { line } else { open };
        if lead == 0 {
            return None;
        }
        let quotes = self.has(SQ | CHAR);
        let more: &[u8] = if self.has(LUA_LONG) {
            b"\"'["
        } else if open != 0 && open != lead {
            if quotes { b"\"'" } else { b"\"\\" }
        } else if self.has(BT) {
            b"\"'`"
        } else if quotes {
            if self.has(CODE_ESC) { b"\"'\\" } else { b"\"'" }
        } else if self.has(DQ) {
            b"\""
        } else {
            b""
        };
        let mut set = vec![b'\n', lead, if open != 0 { open } else { lead }];
        set.extend_from_slice(more);
        Some(Needles::new(&set))
    }

    /// Code of every language without a scanner of its own.
    fn generic_code(&mut self, needles: Option<&Needles>) {
        if self.kind == Kind::Start && self.line_start() {
            return;
        }
        let i = self.i;
        let hit = if self.has(MARKUP) {
            self.markup_hit()
        } else {
            needles.and_then(|n| n.find(self.d, i))
        };
        let hit = hit.unwrap_or(self.d.len());
        if self.kind != Kind::Code && self.has_text(i, hit) {
            self.kind = Kind::Code;
        }
        if hit == self.d.len() {
            self.i = hit;
        } else {
            self.code_hit(hit);
        }
    }

    /// Handles indentation, blank lines and comments that begin a line. Returns whether it moved
    /// the cursor past them; otherwise the line is code.
    fn line_start(&mut self) -> bool {
        self.kind = Kind::Blank;
        let skip = self.d[self.i..].iter().take_while(|b| is_ws(**b)).count();
        self.i += skip;
        let i = self.i;
        let Some(b) = self.at(i) else {
            return true;
        };
        if b == b'\n' {
            self.newline(i);
            return true;
        }
        if b == self.block_leads().0 && self.markup == Markup::Text && self.open_block(i) {
            return true;
        }
        if b == self.line_lead() && self.open_line_comment(i) {
            return true;
        }
        self.kind = Kind::Code;
        self.line_lo = i;
        self.seg_lo = i;
        false
    }

    fn code_hit(&mut self, hit: usize) {
        let b = self.d[hit];
        if b == b'\n' {
            return self.newline(hit);
        }
        if b == b'\\' && self.has(CODE_ESC) {
            self.kind = Kind::Code;
            match self.at(hit + 1) {
                None => self.i = hit + 1,
                Some(b'\n') => self.newline(hit + 1),
                Some(_) => {
                    self.i = hit + 2;
                    self.seg_lo = self.i;
                }
            }
            return;
        }
        if b == self.block_leads().0 && self.markup == Markup::Text && self.open_block(hit) {
            return;
        }
        if self.has(MARKUP) && self.markup_step(hit, b) {
            return;
        }
        if b == self.line_lead() {
            let word = !self.has(HASH_WORD) || {
                let p = self.before(hit);
                is_ws(p) || matches!(p, b';' | b'&' | b'|' | b'(' | b')' | b'<' | b'>')
            };
            if word && self.open_line_comment(hit) {
                return;
            }
        }
        self.kind = Kind::Code;
        self.i = hit + 1;
        match b {
            b'[' if self.has(LUA_LONG) => {
                if let Some(level) = lua_open(&self.d[hit..]) {
                    self.phase = Phase::Str(Str::LuaLong(level));
                    self.i = hit + 2 + level;
                }
            }
            b'"' if self.has(DQ) => {
                if !self.has(MARKUP) || self.markup.quote_opens(self.before(hit)) {
                    self.open_double(hit);
                }
            }
            b'\'' if self.has(SQ) => {
                let opens = if self.has(MARKUP) {
                    self.markup.quote_opens(self.before(hit))
                } else if self.has(JSX) {
                    self.jsx_quote_opens(hit)
                } else {
                    !self.has(SQ_NO_IDENT) || !is_ident(self.before(hit))
                };
                if opens {
                    self.open_quote(hit, b'\'', Str::Single, Str::TripleSingle);
                }
            }
            b'\'' if self.has(CHAR) => {
                self.i = after_char(self.d, hit);
                self.seg_lo = self.i;
            }
            b'`' if self.has(BT) => self.phase = Phase::Str(Str::Backtick),
            _ => {}
        }
    }

    fn open_block(&mut self, at: usize) -> bool {
        let rest = &self.d[at..];
        let starts = |p: &[u8]| rest.starts_with(p).then_some(p.len());
        let len = match self.spec.block {
            Block::None => None,
            Block::SlashStar => starts(b"/*"),
            Block::Html => starts(b"<!--"),
            Block::BraceDash => starts(b"{-"),
            Block::ParenStar => starts(b"(*"),
            Block::Lua => rest.strip_prefix(b"--").and_then(lua_open).map(|level| {
                self.lua_level = level;
                4 + level
            }),
        };
        let Some(len) = len else {
            return false;
        };
        self.phase = Phase::Block { depth: 1 };
        self.mark_comment();
        self.i = at + len;
        true
    }

    fn open_line_comment(&mut self, at: usize) -> bool {
        let rest = &self.d[at..];
        let here = match self.spec.line {
            Line::Slash => rest.starts_with(b"//"),
            Line::Dash => rest.starts_with(b"--"),
            _ => true,
        };
        if here {
            self.mark_comment();
            self.rest_of_line(at + 1);
        }
        here
    }

    fn open_quote(&mut self, hit: usize, q: u8, one: Str, three: Str) {
        self.kind = Kind::Code;
        let tripled = self.has(TRIPLE) && self.d[hit..].starts_with(&[q, q, q]);
        let (mode, len) = if tripled { (three, 3) } else { (one, 1) };
        self.phase = Phase::Str(mode);
        self.i = hit + len;
    }

    fn open_double(&mut self, hit: usize) {
        self.kind = Kind::Code;
        self.i = hit + 1;
        let hashes = self.d[self.seg_lo..hit]
            .iter()
            .rev()
            .take(65535)
            .take_while(|b| **b == b'#')
            .count();
        if self.has(RAW_HASH) && self.is_raw_prefix(hit - hashes) {
            self.phase = Phase::Str(Str::RawHash(hashes));
            return;
        }
        if self.has(SWIFT_RAW) && hashes > 0 {
            let tripled = self.d[hit..].starts_with(b"\"\"\"");
            self.phase = Phase::Str(if tripled {
                self.i = hit + 3;
                Str::RawTriple(hashes)
            } else {
                Str::RawHash(hashes)
            });
            return;
        }
        if self.has(CPP_RAW) && self.open_cpp_raw(hit) {
            return;
        }
        self.open_quote(hit, b'"', Str::Double, Str::TripleDouble);
    }

    /// Whether `r`, `br` or `cr` ends at `end` and is not the tail of an identifier.
    fn is_raw_prefix(&self, end: usize) -> bool {
        if end <= self.seg_lo || self.d[end - 1] != b'r' {
            return false;
        }
        let r = end - 1;
        let p = self.before(r);
        !is_ident(p) || matches!(p, b'b' | b'c') && !is_ident(self.before(r - 1))
    }

    /// `R"delim(`, also after `L`, `u`, `U` or `u8`; the delimiter has at most 16 bytes.
    fn open_cpp_raw(&mut self, hit: usize) -> bool {
        if hit <= self.seg_lo || self.d[hit - 1] != b'R' {
            return false;
        }
        let r = hit - 1;
        let p = self.before(r);
        let prefix = !is_ident(p)
            || matches!(p, b'L' | b'u' | b'U') && !is_ident(self.before(r - 1))
            || p == b'8'
                && r >= self.line_lo + 2
                && self.d[r - 2] == b'u'
                && !is_ident(self.before(r - 2));
        if !prefix {
            return false;
        }
        let from = hit + 1;
        let len = self.d[from..]
            .iter()
            .take(16)
            .take_while(|b| **b > b' ' && !matches!(b, b'(' | b')' | b'\\'))
            .count();
        if self.at(from + len) != Some(b'(') {
            return false;
        }
        self.phase = Phase::Str(Str::CppRaw(from, from + len));
        self.i = from + len + 1;
        true
    }

    fn block(&mut self, depth: u32) {
        if self.kind == Kind::Start {
            self.kind = Kind::Blank;
        }
        let nested = self.has(NEST);
        let (open, close) = self.block_leads();
        let rest = &self.d[self.i..];
        let hit = if nested {
            memchr3(b'\n', open, close, rest)
        } else {
            memchr2(b'\n', close, rest)
        };
        let hit = hit.map_or(self.d.len(), |n| self.i + n);
        if self.kind == Kind::Blank && self.has_text(self.i, hit) {
            self.kind = Kind::Comment;
        }
        self.i = hit;
        match self.at(hit) {
            None => return,
            Some(b'\n') => return self.newline(hit),
            Some(_) => {}
        }
        self.mark_comment();
        let rest = &self.d[hit..];
        let closed = match self.spec.block {
            Block::None => None,
            Block::SlashStar => rest.starts_with(b"*/").then_some(2),
            Block::Html => rest.starts_with(b"-->").then_some(3),
            Block::BraceDash => rest.starts_with(b"-}").then_some(2),
            Block::ParenStar => rest.starts_with(b"*)").then_some(2),
            Block::Lua => lua_closes(rest, self.lua_level).then_some(2 + self.lua_level),
        };
        if let Some(len) = closed {
            self.phase = match depth {
                0 | 1 => Phase::Code,
                _ => Phase::Block { depth: depth - 1 },
            };
            self.i = hit + len;
            self.seg_lo = self.i;
        } else if nested && self.open_block(hit) {
            self.phase = Phase::Block {
                depth: depth.saturating_add(1),
            };
        } else {
            self.i = hit + 1;
        }
    }

    fn string(&mut self, mode: Str) {
        let (q, esc) = match mode {
            Str::Double | Str::TripleDouble => (b'"', !self.has(DQ_RAW)),
            Str::Single | Str::TripleSingle => (b'\'', !self.has(SQ_RAW)),
            Str::Backtick => (b'`', !self.has(BT_RAW)),
            Str::RawHash(_) | Str::RawTriple(_) => (b'"', false),
            Str::CppRaw(..) => (b')', false),
            Str::LuaLong(_) => (b']', false),
        };
        let ends_at_newline = self.has(STR_NO_NL) && matches!(mode, Str::Double | Str::Single);
        while self.i < self.d.len() {
            if self.kind == Kind::Start {
                self.kind = Kind::Blank;
            }
            let rest = &self.d[self.i..];
            let hit = if esc {
                memchr3(b'\n', q, b'\\', rest)
            } else {
                memchr2(b'\n', q, rest)
            };
            let hit = hit.map_or(self.d.len(), |n| self.i + n);
            if self.kind != Kind::Code && self.has_text(self.i, hit) {
                self.kind = Kind::Code;
            }
            let Some(b) = self.at(hit) else {
                self.i = hit;
                return;
            };
            if b == b'\n' {
                self.newline(hit);
                if ends_at_newline {
                    self.phase = Phase::Code;
                    return;
                }
                continue;
            }
            self.kind = Kind::Code;
            if b == b'\\' && esc {
                match self.at(hit + 1) {
                    Some(b'\n') => self.newline(hit + 1),
                    Some(_) => self.i = hit + 2,
                    None => self.i = hit + 1,
                }
                continue;
            }
            let rest = &self.d[hit..];
            let hashes = |at: usize, n: usize| {
                rest.get(at..at + n)
                    .is_some_and(|h| h.iter().all(|b| *b == b'#'))
            };
            let closed = match mode {
                Str::TripleDouble | Str::TripleSingle => {
                    // Up to two more quotes belong to the text before the closing three.
                    match rest.iter().take(6).take_while(|b| **b == q).count() {
                        0..=2 => None,
                        n @ (4 | 5) => Some(n),
                        _ => Some(3),
                    }
                }
                Str::RawHash(n) => hashes(1, n).then_some(1 + n),
                Str::RawTriple(n) => (rest.starts_with(b"\"\"\"") && hashes(3, n)).then_some(3 + n),
                Str::CppRaw(from, to) => {
                    let delim = &self.d[from..to];
                    let tail = rest[1..].strip_prefix(delim);
                    tail.is_some_and(|t| t.first() == Some(&b'"'))
                        .then_some(2 + delim.len())
                }
                Str::LuaLong(n) => lua_closes(rest, n).then_some(2 + n),
                Str::Single if self.has(YAML) && rest.get(1) == Some(&b'\'') => {
                    self.i = hit + 2;
                    continue;
                }
                Str::Double | Str::Single | Str::Backtick => Some(1),
            };
            let Some(len) = closed else {
                self.i = hit + 1;
                continue;
            };
            self.node = Node::Closed;
            self.phase = Phase::Code;
            self.i = hit + len;
            self.seg_lo = self.i;
            return;
        }
    }
}

/// `[`, any number of `=`, `[`: the number of `=`.
fn lua_open(d: &[u8]) -> Option<usize> {
    let rest = d.strip_prefix(b"[")?;
    let level = rest.iter().take(65535).take_while(|b| **b == b'=').count();
    (rest.get(level) == Some(&b'[')).then_some(level)
}

fn lua_closes(d: &[u8], level: usize) -> bool {
    d[0] == b']' && d.get(1 + level) == Some(&b']') && d[1..1 + level].iter().all(|b| *b == b'=')
}

/// The end of the character literal at `at`, or the byte after the quote when it is none.
fn after_char(d: &[u8], at: usize) -> usize {
    let get = |i: usize| d.get(at + i).copied();
    let close = |from: usize, to: usize, stop_at_ws: bool| {
        for k in from..to.min(d.len() - at) {
            match d[at + k] {
                b'\'' => return at + k + 1,
                b'\n' => break,
                b if stop_at_ws && is_ws(b) => break,
                _ => {}
            }
        }
        at + 1
    };
    match (get(1), get(2)) {
        (Some(c), Some(b'\'')) if !matches!(c, b'\\' | b'\'' | b'\n') => at + 3,
        (Some(b'\\'), Some(c)) if c != b'\n' && get(3).is_some() => close(3, 13, true),
        (Some(c), Some(_)) if c >= 0x80 => close(2, 6, false),
        _ => at + 1,
    }
}
