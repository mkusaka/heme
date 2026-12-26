//! Line classification of one file, in pieces of any size.
//!
//! A [`Cursor`] walks once over a [`Chunk`] of the text. Its [`Phase`] says what it is inside, and
//! a [`State`] carries this and all else over to the next chunk. Blocks of 64 bytes are classified
//! at once where they can be: see `code.rs`, `markup.rs` and `yaml.rs`. Everything that is rare or
//! close to the end of a chunk goes through the rules in this file, one token after the other.
//!
//! The rules, including where they give up on real grammars, are those of the pinned Blood version.
mod code;
mod js;
mod markup;
mod stream;
mod yaml;

use crate::lang::flag::*;
use crate::lang::{Block, Line, Spec};
use crate::simd::{Set, WIDTH, find};
use markup::Markup;
pub use stream::{Buffer, count_fd};
#[cfg(test)]
pub use stream::{READ_CHUNK, count_bytes, finish, step};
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

/// More `#` or `=` than this do not belong to a delimiter.
const MAX_HASHES: usize = 65535;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Str {
    Double,
    Single,
    Backtick,
    TripleDouble,
    TripleSingle,
    /// `"` and [`State::hashes`] times `#`.
    RawHash,
    RawTriple,
    /// `)`, [`State::cpp`], `"`.
    CppRaw,
    /// `]`, [`State::hashes`] times `=`, `]`.
    LuaLong,
}

/// What the cursor is inside.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Code,
    LineComment,
    Block {
        depth: u32,
    },
    Str(Str),
    /// A string whose last byte in the chunk was a backslash.
    StrEscaped(Str),
    Regex {
        in_class: bool,
    },
    RegexEscaped {
        in_class: bool,
    },
    /// A `'` in a `'` string of YAML ended the chunk. Another one makes it an apostrophe.
    YamlQuote,
}

/// What the current line has shown so far. Code wins over a comment on the same line.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Start,
    Blank,
    Comment,
    Code,
}

/// Up to ten bytes of an identifier, or the fact that it is longer.
#[derive(Clone, Copy, Debug)]
struct Word {
    bytes: [u8; 10],
    len: u8,
}

impl Word {
    const EMPTY: Word = Word {
        bytes: [0; 10],
        len: 0,
    };
    fn push(&mut self, more: &[u8]) {
        let len = usize::from(self.len);
        match self.bytes.get_mut(len..len + more.len()) {
            Some(to) => {
                to.copy_from_slice(more);
                self.len += more.len() as u8;
            }
            None => self.len = 11,
        }
    }
    /// Its bytes, if they are all here.
    fn get(&self) -> Option<&[u8]> {
        self.bytes.get(..usize::from(self.len))
    }
}

/// The text between `"` and `(` of a raw string in C++.
#[derive(Clone, Copy, Debug)]
struct Delimiter {
    bytes: [u8; 16],
    len: u8,
}

impl Delimiter {
    fn get(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
}

/// What the scan of the next chunk has to know.
#[derive(Clone, Copy, Debug)]
pub struct State {
    phase: Phase,
    /// The `#` of a raw string, or the `=` of a long bracket in Lua.
    hashes: u32,
    /// Open `[` and `{` in YAML.
    flow: u32,
    kind: Kind,
    /// The byte before the chunk, or a space at the start of a line.
    prev: u8,
    markup: Markup,
    node: Node,
    /// The identifier that ended the chunk, for JSX.
    tail: Word,
    cpp: Delimiter,
    js: js::State,
}

impl State {
    pub fn new() -> State {
        State {
            phase: Phase::Code,
            hashes: 0,
            flow: 0,
            kind: Kind::Start,
            prev: b' ',
            markup: Markup::Text,
            node: Node::LineStart,
            tail: Word::EMPTY,
            cpp: Delimiter {
                bytes: [0; 16],
                len: 0,
            },
            js: js::State::new(),
        }
    }
}

/// The bytes at which code stops besides the first one of a comment, a NUL and the end of a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stops {
    Quotes,
    QuotesEscape,
    Ticks,
    Lua,
    Markup,
    /// A block comment that starts unlike a line comment, and both quotes.
    Opener,
    OpenerDoubleEscape,
    Double,
    Lead,
}

/// A piece of the text, and what does not change during its scan.
#[derive(Clone, Copy)]
struct Chunk<'a> {
    d: &'a [u8],
    spec: Spec,
    /// More bytes follow, so that a delimiter at the end can be incomplete.
    partial: bool,
    /// First bytes of a line comment and of a block comment's opener and closer, or 0.
    line_lead: u8,
    open: u8,
    close: u8,
    /// The line comment's one, or else that of the opener. 0 in a language without comments.
    lead: u8,
    stops: Stops,
}

impl<'a> Chunk<'a> {
    fn new(d: &'a [u8], spec: Spec, partial: bool) -> Chunk<'a> {
        let has = |f: u32| spec.flags & f != 0;
        let line_lead = match spec.line {
            Line::None => 0,
            Line::Slash => b'/',
            Line::Hash => b'#',
            Line::Dash => b'-',
            Line::Semi => b';',
            Line::Percent => b'%',
        };
        let (open, close) = match spec.block {
            Block::None => (0, 0),
            Block::SlashStar => (b'/', b'*'),
            Block::Html => (b'<', b'-'),
            Block::BraceDash => (b'{', b'-'),
            Block::ParenStar => (b'(', b'*'),
            Block::Lua => (b'-', b']'),
        };
        let lead = if line_lead != 0 { line_lead } else { open };
        let quotes = has(SQ | CHAR);
        let stops = if has(LUA_LONG) {
            Stops::Lua
        } else if has(MARKUP) {
            Stops::Markup
        } else if open != 0 && open != lead {
            if quotes {
                Stops::Opener
            } else {
                Stops::OpenerDoubleEscape
            }
        } else if has(BT) {
            Stops::Ticks
        } else if quotes {
            if has(CODE_ESC) {
                Stops::QuotesEscape
            } else {
                Stops::Quotes
            }
        } else if has(DQ) {
            Stops::Double
        } else {
            Stops::Lead
        };
        Chunk {
            d,
            spec,
            partial,
            line_lead,
            open,
            close,
            lead,
            stops,
        }
    }

    #[inline(always)]
    fn has(&self, f: u32) -> bool {
        self.spec.flags & f != 0
    }

    fn end(&self) -> usize {
        self.d.len()
    }

    #[inline(always)]
    fn at(&self, i: usize) -> Option<u8> {
        self.d.get(i).copied()
    }

    /// Whether a delimiter of `need` bytes at `at` waits for the next chunk: when something before
    /// it can be taken off now, or when the chunk is too short for it.
    #[inline(always)]
    fn waits(&self, at: usize, need: usize) -> bool {
        self.partial && at + need > self.end() && (at > 0 || self.end() < need)
    }

    /// The same for a delimiter that can have any number of `=`.
    fn waits_long(&self, at: usize) -> bool {
        self.partial && (at > 0 || self.end() < MAX_HASHES + 4)
    }

    /// The set of all bytes at which code stops.
    fn stop_set(&self) -> Set {
        let l = self.lead;
        Set::new(match self.stops {
            Stops::Quotes => [l, l, b'"', b'\''],
            Stops::QuotesEscape => [l, b'"', b'\'', b'\\'],
            Stops::Ticks => [l, b'"', b'\'', b'`'],
            Stops::Opener => [l, self.open, b'"', b'\''],
            Stops::OpenerDoubleEscape => [l, self.open, b'"', b'\\'],
            Stops::Double => [l, l, l, b'"'],
            Stops::Lua | Stops::Markup | Stops::Lead => [l; 4],
        })
    }

    fn find_stop(&self, from: usize, markup: Markup) -> usize {
        let (d, l) = (self.d, self.lead);
        match self.stops {
            Stops::Quotes => find(d, from, [0, b'\n', l, b'"', b'\'']),
            Stops::QuotesEscape => find(d, from, [0, b'\n', l, b'"', b'\'', b'\\']),
            Stops::Ticks => find(d, from, [0, b'\n', l, b'"', b'\'', b'`']),
            Stops::Lua => find(d, from, [0, b'\n', l, b'"', b'\'', b'[']),
            Stops::Markup if markup.in_tag() => find(d, from, [0, b'\n', b'>', b'"', b'\'']),
            Stops::Markup => find(d, from, [0, b'\n', b'<']),
            Stops::Opener => find(d, from, [0, b'\n', l, self.open, b'"', b'\'']),
            Stops::OpenerDoubleEscape => find(d, from, [0, b'\n', l, self.open, b'"', b'\\']),
            Stops::Double => find(d, from, [0, b'\n', l, b'"']),
            Stops::Lead => find(d, from, [0, b'\n', l]),
        }
    }

    /// Where to stop before `end`, so that the start of a raw string (`r###`, `br###`, `###`,
    /// `u8R`) stays together with a `"` that follows.
    fn without_prefix(&self, seg_lo: usize, end: usize) -> usize {
        let part = &self.d[seg_lo.min(end)..end];
        let hashes = || {
            let last = part.iter().rev().take(MAX_HASHES);
            last.take_while(|b| **b == b'#').count()
        };
        let cut = if self.has(RAW_HASH) {
            let hashes = hashes();
            let before = &part[..part.len() - hashes];
            match before {
                [.., b'b' | b'c', b'r'] => hashes + 2,
                [.., b'r'] => hashes + 1,
                [.., b'b' | b'c'] if hashes == 0 => 1,
                _ => 0,
            }
        } else if self.has(SWIFT_RAW) {
            hashes()
        } else if self.has(CPP_RAW) {
            let mut rest = part;
            rest = rest.strip_suffix(b"R").unwrap_or(rest);
            rest = rest.strip_suffix(b"8").unwrap_or(rest);
            if let [before @ .., b'L' | b'u' | b'U'] = rest {
                rest = before;
            }
            part.len() - rest.len()
        } else {
            0
        };
        end - cut
    }

    /// The same, unless nothing would be left of a chunk with more than `slack` bytes.
    fn cut(&self, seg_lo: usize, at: usize, slack: usize) -> usize {
        let cut = self.without_prefix(seg_lo, at);
        if cut > 0 || self.end() <= slack {
            cut
        } else {
            at
        }
    }
}

/// What one step of the scanner asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Go,
    /// The rest waits for the next chunk, or there is none.
    Stop,
    Binary,
    /// Nothing starts here, and the next rule has its turn.
    Pass,
}

struct Cursor<'a> {
    c: Chunk<'a>,
    st: State,
    i: usize,
    /// Look-behind for identifiers stops here: the first token of the line.
    line_lo: usize,
    /// Look-behind for raw string prefixes stops here: the end of the last string or comment.
    seg_lo: usize,
    code: u64,
    comments: u64,
    blanks: u64,
}

#[inline(always)]
fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | 11 | 12)
}

#[inline(always)]
fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether a `#` after this byte starts a word of the shell.
#[inline(always)]
fn is_word_end(b: u8) -> bool {
    is_ws(b) || matches!(b, b';' | b'&' | b'|' | b'(' | b')' | b'<' | b'>')
}

#[inline(always)]
fn has_text(d: &[u8]) -> bool {
    let words = d.as_chunks::<8>().0.iter();
    let spaces = words.take_while(|w| **w == [b' '; 8]).count() * 8;
    d[spaces..].iter().any(|b| !is_ws(*b))
}

/// Counts the lines of a chunk. Returns how much of it was used, or `None` for a NUL byte. In a
/// chunk that is `partial` a delimiter at the end can be left for the next one.
pub fn scan_chunk(
    d: &[u8],
    spec: Spec,
    st: &mut State,
    counts: &mut Counts,
    partial: bool,
) -> Option<usize> {
    let mut k = Cursor {
        c: Chunk::new(d, spec, partial),
        st: *st,
        i: 0,
        line_lo: 0,
        seg_lo: 0,
        code: 0,
        comments: 0,
        blanks: 0,
    };
    k.run()?;
    k.leave();
    *st = k.st;
    counts.lines += k.code + k.comments + k.blanks;
    counts.code += k.code;
    counts.comments += k.comments;
    counts.blanks += k.blanks;
    Some(k.i)
}

impl<'a> Cursor<'a> {
    /// Up to eleven bytes of the identifier before `at`.
    fn word_before(&self, at: usize) -> &'a [u8] {
        let before = self.c.d[self.line_lo..at].iter().rev().take(11);
        &self.c.d[at - before.take_while(|b| js::is_js_ident(**b)).count()..at]
    }
}

/// The scanners of the phases are kept apart, or each has to do with fewer registers.
impl Cursor<'_> {
    fn run(&mut self) -> Option<()> {
        let c = self.c;
        let end = c.end();
        let plain = c.lead == 0;
        let other = [Stops::Markup, Stops::Lua].contains(&c.stops);
        let blocks = !plain && !c.has(YAML | JS_REGEX) && !other;
        // Where code can be scanned in blocks.
        let limit = if !blocks {
            0
        } else if c.partial {
            c.without_prefix(0, end)
        } else {
            end
        };
        let stops = c.stop_set();
        while self.i < end {
            let wide = self.i + WIDTH <= end;
            let step = match self.st.phase {
                Phase::Code if plain && wide => self.plain_blocks(),
                Phase::Code => {
                    let step = if self.i + WIDTH <= limit {
                        self.code_blocks(limit, &stops)
                    } else if c.has(JS_REGEX) {
                        self.js_code()
                    } else if c.has(YAML) {
                        self.yaml_code()
                    } else if c.has(MARKUP) && c.spec.block == Block::Html {
                        self.markup_code()
                    } else {
                        Step::Pass
                    };
                    if step == Step::Pass && self.i < end {
                        self.token()
                    } else {
                        step
                    }
                }
                Phase::Str(mode) => self.string(mode),
                Phase::Block { .. } => {
                    let step = if wide && c.spec.block == Block::SlashStar {
                        self.comment_blocks()
                    } else {
                        Step::Pass
                    };
                    match self.st.phase {
                        Phase::Block { depth } if step == Step::Pass && self.i < end => {
                            self.block(depth)
                        }
                        _ => step,
                    }
                }
                Phase::Regex { in_class } => self.regex(in_class),
                Phase::RegexEscaped { in_class } => {
                    self.after_escape(Phase::Regex { in_class }, Phase::Code)
                }
                Phase::StrEscaped(mode) => self.after_escape(Phase::Str(mode), Phase::Str(mode)),
                Phase::YamlQuote => {
                    if c.d[self.i] == b'\'' {
                        self.st.phase = Phase::Str(Str::Single);
                        self.st.kind = Kind::Code;
                        self.i += 1;
                    } else {
                        self.st.phase = Phase::Code;
                        self.st.node = Node::Closed;
                        self.seg_lo = self.i;
                    }
                    Step::Go
                }
                Phase::LineComment => self.rest_of_line(self.i, Phase::LineComment),
            };
            match step {
                Step::Binary => return None,
                Step::Stop => break,
                Step::Go | Step::Pass => {}
            }
        }
        Some(())
    }

    /// Leaves the state for the next chunk, or ends the last line.
    fn leave(&mut self) {
        let c = self.c;
        if c.partial {
            if c.has(JSX) {
                if self.st.phase != Phase::Code || self.st.kind == Kind::Start {
                    self.st.tail = Word::EMPTY;
                } else if self.i > 0 {
                    let word = self.word_before(self.i);
                    if word.len() < self.i {
                        self.st.tail = Word::EMPTY;
                    }
                    self.st.tail.push(word);
                }
            }
            if self.st.kind != Kind::Start && self.i > 0 {
                self.st.prev = c.d[self.i - 1];
            }
        } else if self.st.kind != Kind::Start {
            self.tally();
        }
    }

    #[inline(always)]
    fn tally(&mut self) {
        match self.st.kind {
            Kind::Code => self.code += 1,
            Kind::Comment => self.comments += 1,
            Kind::Start | Kind::Blank => self.blanks += 1,
        }
        self.st.kind = Kind::Start;
    }

    /// Counts the line that ends at `nl`.
    #[inline(always)]
    fn newline(&mut self, nl: usize) {
        self.tally();
        self.st.prev = b' ';
        self.st.node = Node::LineStart;
        self.i = nl + 1;
        self.line_lo = self.i;
        self.seg_lo = self.i;
    }

    #[inline(always)]
    fn mark_comment(&mut self) {
        if self.st.kind != Kind::Code {
            self.st.kind = Kind::Comment;
        }
    }

    /// Skips to the end of the line. If it is not in this chunk, the next one starts in `open`.
    #[inline(always)]
    fn rest_of_line(&mut self, from: usize, open: Phase) -> Step {
        let nl = find(self.c.d, from, [0, b'\n']);
        match self.c.at(nl) {
            None => {
                self.st.phase = open;
                self.i = nl;
            }
            Some(0) => return Step::Binary,
            Some(_) => {
                self.st.phase = Phase::Code;
                self.newline(nl);
            }
        }
        Step::Go
    }

    /// The byte before `at` on this line, or a space at its first token.
    #[inline(always)]
    fn before(&self, at: usize) -> u8 {
        byte_before(self.c.d, at, self.line_lo, self.st.prev)
    }

    /// Leaves the rest for the next chunk.
    fn stop_at(&mut self, i: usize) -> Step {
        self.i = i;
        Step::Stop
    }

    /// Goes on at `i` in `phase`, after code.
    fn enter(&mut self, phase: Phase, i: usize) -> Step {
        self.st.kind = Kind::Code;
        self.st.phase = phase;
        self.i = i;
        Step::Go
    }

    /// Goes on at `i` with code, after the end of something else.
    fn close(&mut self, i: usize) -> Step {
        self.seg_lo = i;
        self.enter(Phase::Code, i)
    }

    /// One token of code by the general rules.
    #[inline(never)]
    fn token(&mut self) -> Step {
        if self.st.kind == Kind::Start {
            let step = self.line_start();
            if step != Step::Pass {
                return step;
            }
        }
        self.code()
    }

    /// Handles indentation, blank lines and comments that begin a line. Passes at the first token
    /// of code.
    fn line_start(&mut self) -> Step {
        let c = self.c;
        self.st.kind = Kind::Blank;
        let from = self.i;
        let rest = &c.d[from..];
        let words = rest.as_chunks::<8>().0.iter();
        let spaces = words.take_while(|w| **w == [b' '; 8]).count() * 8;
        let more = rest[spaces..].iter().take_while(|b| is_ws(**b)).count();
        self.i += spaces + more;
        if self.i > from && self.st.node == Node::LineStart {
            self.st.node = Node::Ready;
        }
        let i = self.i;
        let Some(b) = c.at(i) else {
            return Step::Stop;
        };
        if b == b'\n' {
            self.newline(i);
            return Step::Go;
        }
        if b == 0 {
            return Step::Binary;
        }
        if c.lead == 0 {
            self.st.kind = Kind::Code;
            return self.rest_of_line(i + 1, Phase::Code);
        }
        for block in [true, false] {
            let step = if block && b == c.open && self.st.markup == Markup::Text {
                self.open_block(i)
            } else if !block && b == c.line_lead {
                self.open_line_comment(i, true)
            } else {
                continue;
            };
            if step == Step::Stop {
                self.st.kind = Kind::Start;
            }
            if step != Step::Pass {
                return step;
            }
        }
        self.st.kind = Kind::Code;
        self.line_lo = i;
        self.seg_lo = i;
        Step::Pass
    }

    /// Code after the first token of a line, up to the next one that matters.
    fn code(&mut self) -> Step {
        let c = self.c;
        let i = self.i;
        if c.lead == 0 {
            let nl = find(c.d, i, [0, b'\n']);
            if self.st.kind != Kind::Code && has_text(&c.d[i..nl]) {
                self.st.kind = Kind::Code;
            }
            return self.rest_of_line(nl, Phase::Code);
        }
        let hit = c.find_stop(i, self.st.markup);
        let found = hit < c.end();
        let hit = if found || !c.partial {
            hit
        } else {
            c.cut(self.seg_lo, hit, MAX_HASHES + 4)
        };
        if self.st.kind != Kind::Code && hit > i && has_text(&c.d[i..hit]) {
            self.st.kind = Kind::Code;
        }
        if found {
            self.code_hit(hit)
        } else {
            self.stop_at(hit)
        }
    }

    fn code_hit(&mut self, hit: usize) -> Step {
        let c = self.c;
        let b = c.d[hit];
        if b == 0 {
            return Step::Binary;
        }
        if b == b'\n' {
            self.newline(hit);
            return Step::Go;
        }
        if b == b'\\' && c.has(CODE_ESC) {
            if c.waits(hit, 2) {
                return self.stop_at(hit);
            }
            self.st.kind = Kind::Code;
            match c.at(hit + 1) {
                None => self.i = hit + 1,
                Some(0) => return Step::Binary,
                Some(b'\n') => self.newline(hit + 1),
                Some(_) => return self.close(hit + 2),
            }
            return Step::Go;
        }
        if b == c.open && self.st.markup == Markup::Text {
            let step = self.open_block(hit);
            if step != Step::Pass {
                return step;
            }
        }
        if c.has(MARKUP) {
            let step = self.markup_step(hit, b);
            if step != Step::Pass {
                return step;
            }
        }
        if b == c.line_lead {
            let word = !c.has(HASH_WORD) || is_word_end(self.before(hit));
            let step = self.open_line_comment(hit, word);
            if step != Step::Pass {
                return step;
            }
        }
        match b {
            b'[' if c.has(LUA_LONG) => match lua_open(&c.d[hit..]) {
                Bracket::Incomplete if c.waits_long(hit) => self.stop_at(hit),
                Bracket::Level(level) => {
                    self.st.hashes = level as u32;
                    self.enter(Phase::Str(Str::LuaLong), hit + 2 + level)
                }
                _ => self.enter(Phase::Code, hit + 1),
            },
            b'"' if c.has(DQ) && (!c.has(MARKUP) || self.markup_quote_opens(hit)) => {
                self.open_double(hit)
            }
            b'\'' if c.has(SQ) => {
                let opens = if c.has(MARKUP) {
                    self.markup_quote_opens(hit)
                } else if c.has(JSX) {
                    self.jsx_quote_opens(hit)
                } else {
                    !c.has(SQ_NO_IDENT) || !is_ident(self.before(hit))
                };
                if opens {
                    self.open_quote(hit, b'\'', Str::Single, Str::TripleSingle)
                } else {
                    self.enter(Phase::Code, hit + 1)
                }
            }
            b'\'' if c.has(CHAR) => {
                if c.waits(hit, 13) {
                    return self.stop_at(hit);
                }
                self.close(after_char(c.d, hit))
            }
            b'`' if c.has(BT) => self.enter(Phase::Str(Str::Backtick), hit + 1),
            _ => self.enter(Phase::Code, hit + 1),
        }
    }

    fn open_block(&mut self, at: usize) -> Step {
        let c = self.c;
        let need = match c.spec.block {
            Block::None => 1,
            Block::Html | Block::Lua => 4,
            _ => 2,
        };
        if c.waits(at, need) {
            return self.stop_at(at);
        }
        let rest = &c.d[at..];
        let len = match c.spec.block {
            Block::Lua => match rest.strip_prefix(b"--").map(lua_open) {
                Some(Bracket::Incomplete) if c.waits_long(at) => return self.stop_at(at),
                Some(Bracket::Level(level)) => {
                    self.st.hashes = level as u32;
                    Some(4 + level)
                }
                _ => None,
            },
            other => opener(other).and_then(|o| rest.starts_with(o).then_some(o.len())),
        };
        let Some(len) = len else {
            return Step::Pass;
        };
        self.st.phase = Phase::Block { depth: 1 };
        self.mark_comment();
        self.i = at + len;
        Step::Go
    }

    /// `word` says whether a `#` of the shell starts a word here.
    fn open_line_comment(&mut self, at: usize, word: bool) -> Step {
        let c = self.c;
        let double = matches!(c.spec.line, Line::Slash | Line::Dash);
        if double && c.waits(at, 2) {
            return self.stop_at(at);
        }
        if !word || double && c.at(at + 1) != Some(c.line_lead) {
            return Step::Pass;
        }
        self.mark_comment();
        self.rest_of_line(at + 1, Phase::LineComment)
    }

    fn open_quote(&mut self, hit: usize, q: u8, one: Str, three: Str) -> Step {
        let c = self.c;
        let triples = c.has(TRIPLE);
        if triples && c.waits(hit, 3) {
            return self.stop_at(hit);
        }
        if triples && c.d[hit..].starts_with(&[q, q, q]) {
            self.enter(Phase::Str(three), hit + 3)
        } else {
            self.enter(Phase::Str(one), hit + 1)
        }
    }

    fn open_double(&mut self, hit: usize) -> Step {
        let c = self.c;
        if c.has(RAW_HASH)
            && let Some(hashes) = raw_hashes(c.d, self.seg_lo, self.line_lo, self.st.prev, hit)
        {
            self.st.hashes = hashes;
            return self.enter(Phase::Str(Str::RawHash), hit + 1);
        }
        if c.has(SWIFT_RAW) {
            let hashes = hashes_before(c.d, self.seg_lo, hit);
            if hashes > 0 {
                if c.waits(hit, 3) {
                    return self.stop_at(c.cut(self.seg_lo, hit, MAX_HASHES + 4));
                }
                self.st.hashes = hashes as u32;
                return if c.d[hit..].starts_with(b"\"\"\"") {
                    self.enter(Phase::Str(Str::RawTriple), hit + 3)
                } else {
                    self.enter(Phase::Str(Str::RawHash), hit + 1)
                };
            }
        }
        if c.has(CPP_RAW) && hit > self.seg_lo && c.d[hit - 1] == b'R' {
            if c.waits(hit, 18) {
                return self.stop_at(c.cut(self.seg_lo, hit, 24));
            }
            if let Some(next) = self.open_cpp_raw(hit) {
                return self.enter(Phase::Str(Str::CppRaw), next);
            }
        }
        self.open_quote(hit, b'"', Str::Double, Str::TripleDouble)
    }

    /// `R"delim(`, also after `L`, `u`, `U` or `u8`; the delimiter has at most 16 bytes. Returns
    /// where the text starts.
    fn open_cpp_raw(&mut self, hit: usize) -> Option<usize> {
        let d = self.c.d;
        let r = hit - 1;
        let p = self.before(r);
        let prefix = !is_ident(p)
            || r > self.line_lo
                && (matches!(p, b'L' | b'u' | b'U') && !is_ident(self.before(r - 1))
                    || p == b'8'
                        && r >= self.line_lo + 2
                        && d[r - 2] == b'u'
                        && !is_ident(self.before(r - 2)));
        if !prefix {
            return None;
        }
        let rest = &d[hit + 1..];
        let text = |b: &&u8| **b > b' ' && !matches!(b, b'(' | b')' | b'\\');
        let len = rest.iter().take(16).take_while(text).count();
        if rest.get(len) != Some(&b'(') {
            return None;
        }
        self.st.cpp.bytes[..len].copy_from_slice(&rest[..len]);
        self.st.cpp.len = len as u8;
        Some(hit + 1 + len + 1)
    }

    #[inline(never)]
    fn block(&mut self, depth: u32) -> Step {
        let c = self.c;
        if self.st.kind == Kind::Start {
            self.st.kind = Kind::Blank;
        }
        let nested = c.has(NEST);
        let hit = if nested {
            find(c.d, self.i, [0, b'\n', c.open, c.close])
        } else {
            find(c.d, self.i, [0, b'\n', c.close])
        };
        if self.st.kind == Kind::Blank && has_text(&c.d[self.i..hit]) {
            self.st.kind = Kind::Comment;
        }
        let b = match c.at(hit) {
            None => return self.stop_at(hit),
            Some(0) => return Step::Binary,
            Some(b'\n') => {
                self.newline(hit);
                return Step::Go;
            }
            Some(b) => b,
        };
        let level = self.st.hashes as usize;
        let closer: &[u8] = match c.spec.block {
            Block::None | Block::Lua => b"",
            Block::SlashStar => b"*/",
            Block::Html => b"-->",
            Block::BraceDash => b"-}",
            Block::ParenStar => b"*)",
        };
        let closer_len = match c.spec.block {
            Block::Lua => 2 + level,
            _ => closer.len(),
        };
        let opener = opener(c.spec.block).filter(|_| nested);
        if c.partial {
            let close = if b == c.close { closer_len } else { 1 };
            let open = if b == c.open {
                opener.map_or(1, <[u8]>::len)
            } else {
                1
            };
            if c.waits(hit, close.max(open)) {
                return self.stop_at(hit);
            }
        }
        self.mark_comment();
        let rest = &c.d[hit..];
        let closed = match c.spec.block {
            Block::Lua => lua_closes(rest, level),
            _ => rest.starts_with(closer),
        };
        if closed {
            self.st.phase = match depth {
                0 | 1 => Phase::Code,
                _ => Phase::Block { depth: depth - 1 },
            };
            self.i = hit + closer_len;
            self.seg_lo = self.i;
        } else if let Some(o) = opener.filter(|o| rest.starts_with(o)) {
            let depth = depth.saturating_add(1);
            self.st.phase = Phase::Block { depth };
            self.i = hit + o.len();
        } else {
            self.i = hit + 1;
        }
        Step::Go
    }

    /// The byte after a backslash that ended the chunk before. A line ends in `after_line`.
    fn after_escape(&mut self, phase: Phase, after_line: Phase) -> Step {
        if self.st.kind == Kind::Start {
            self.st.kind = Kind::Blank;
        }
        match self.c.d[self.i] {
            0 => return Step::Binary,
            b'\n' => {
                self.st.phase = after_line;
                self.newline(self.i);
            }
            _ => return self.enter(phase, self.i + 1),
        }
        Step::Go
    }

    #[inline(never)]
    fn string(&mut self, mode: Str) -> Step {
        let c = self.c;
        let d = c.d;
        let (q, escapes) = match mode {
            Str::Double | Str::TripleDouble => (b'"', !c.has(DQ_RAW)),
            Str::Single | Str::TripleSingle => (b'\'', !c.has(SQ_RAW)),
            Str::Backtick => (b'`', !c.has(BT_RAW)),
            Str::RawHash | Str::RawTriple => (b'"', false),
            Str::CppRaw => (b')', false),
            Str::LuaLong => (b']', false),
        };
        let ends_at_newline = c.has(STR_NO_NL) && matches!(mode, Str::Double | Str::Single);
        while self.i < d.len() {
            if self.st.kind == Kind::Start {
                self.st.kind = Kind::Blank;
            }
            let hit = if escapes {
                find(d, self.i, [0, b'\n', q, b'\\'])
            } else {
                find(d, self.i, [0, b'\n', q])
            };
            if self.st.kind != Kind::Code && has_text(&d[self.i..hit]) {
                self.st.kind = Kind::Code;
            }
            let b = match c.at(hit) {
                None => return self.stop_at(hit),
                Some(0) => return Step::Binary,
                Some(b'\n') => {
                    self.newline(hit);
                    if ends_at_newline {
                        self.st.phase = Phase::Code;
                        return Step::Go;
                    }
                    continue;
                }
                Some(b) => b,
            };
            if b == b'\\' && escapes {
                self.st.kind = Kind::Code;
                match c.at(hit + 1) {
                    None => {
                        self.st.phase = Phase::StrEscaped(mode);
                        return self.stop_at(hit + 1);
                    }
                    Some(0) => return Step::Binary,
                    Some(b'\n') => self.newline(hit + 1),
                    Some(_) => self.i = hit + 2,
                }
                continue;
            }
            let hashes = self.st.hashes as usize;
            let delimiter = self.st.cpp.get();
            let need = match mode {
                Str::Double | Str::Single | Str::Backtick => 1,
                Str::TripleDouble | Str::TripleSingle => 6,
                Str::RawHash => 1 + hashes,
                Str::RawTriple => 3 + hashes,
                Str::CppRaw => 2 + delimiter.len(),
                Str::LuaLong => 2 + hashes,
            };
            if need > 1 && c.waits(hit, need) {
                return self.stop_at(hit);
            }
            let rest = &d[hit..];
            let sharps = |at: usize| {
                let part = rest.get(at..at + hashes);
                part.is_some_and(|h| h.iter().all(|b| *b == b'#'))
            };
            let len = match mode {
                Str::TripleDouble | Str::TripleSingle => {
                    // Up to two more quotes belong to the text before the closing three.
                    match rest.iter().take(6).take_while(|b| **b == q).count() {
                        0..=2 => None,
                        n @ (4 | 5) => Some(n),
                        _ => Some(3),
                    }
                }
                Str::RawHash => sharps(1).then_some(need),
                Str::RawTriple => (rest.starts_with(b"\"\"\"") && sharps(3)).then_some(need),
                Str::CppRaw => {
                    let tail = rest[1..].strip_prefix(delimiter);
                    let closed = tail.is_some_and(|t| t.first() == Some(&b'"'));
                    closed.then_some(need)
                }
                Str::LuaLong => lua_closes(rest, hashes).then_some(need),
                Str::Single if c.has(YAML) => match rest.get(1) {
                    Some(b'\'') => {
                        self.st.kind = Kind::Code;
                        self.i = hit + 2;
                        continue;
                    }
                    None if c.partial => {
                        self.enter(Phase::YamlQuote, hit + 1);
                        return Step::Stop;
                    }
                    _ => Some(1),
                },
                Str::Double | Str::Single | Str::Backtick => Some(1),
            };
            self.st.kind = Kind::Code;
            let Some(len) = len else {
                self.i = hit + 1;
                continue;
            };
            if c.has(YAML) {
                self.st.node = Node::Closed;
            }
            return self.close(hit + len);
        }
        Step::Stop
    }
}

#[inline(always)]
fn byte_before(d: &[u8], at: usize, line_lo: usize, prev: u8) -> u8 {
    if at > line_lo {
        d[at - 1]
    } else if at == 0 {
        prev
    } else {
        b' '
    }
}

fn hashes_before(d: &[u8], seg_lo: usize, at: usize) -> usize {
    let last = d[seg_lo.min(at)..at].iter().rev().take(MAX_HASHES);
    last.take_while(|b| **b == b'#').count()
}

/// The number of `#` between `r`, `br` or `cr` and the quote at `hit`. The prefix must not be the
/// tail of an identifier.
fn raw_hashes(d: &[u8], seg_lo: usize, line_lo: usize, prev: u8, hit: usize) -> Option<u32> {
    let hashes = hashes_before(d, seg_lo, hit);
    let end = hit - hashes;
    if end <= seg_lo || d[end - 1] != b'r' {
        return None;
    }
    let before = |at: usize| byte_before(d, at, line_lo, prev);
    let r = end - 1;
    let p = before(r);
    let whole = !is_ident(p) || r > line_lo && matches!(p, b'b' | b'c') && !is_ident(before(r - 1));
    whole.then_some(hashes as u32)
}

/// How a block comment starts. That of Lua has no fixed text.
fn opener(b: Block) -> Option<&'static [u8]> {
    match b {
        Block::None | Block::Lua => None,
        Block::SlashStar => Some(b"/*"),
        Block::Html => Some(b"<!--"),
        Block::BraceDash => Some(b"{-"),
        Block::ParenStar => Some(b"(*"),
    }
}

/// A long bracket of Lua.
enum Bracket {
    None,
    /// The text ends before it does.
    Incomplete,
    /// The number of `=`.
    Level(usize),
}

/// `[`, any number of `=`, `[`.
fn lua_open(d: &[u8]) -> Bracket {
    let Some(rest) = d.strip_prefix(b"[") else {
        return Bracket::None;
    };
    let equals = rest.iter().take(MAX_HASHES).take_while(|b| **b == b'=');
    let level = equals.count();
    match rest.get(level) {
        None => Bracket::Incomplete,
        Some(b'[') => Bracket::Level(level),
        Some(_) => Bracket::None,
    }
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
                b'\n' | 0 => break,
                b if stop_at_ws && is_ws(b) => break,
                _ => {}
            }
        }
        at + 1
    };
    match (get(1), get(2)) {
        (Some(c), Some(b'\'')) if !matches!(c, b'\\' | b'\'' | b'\n' | 0) => at + 3,
        (Some(b'\\'), Some(c)) if !matches!(c, b'\n' | 0) && get(3).is_some() => close(3, 13, true),
        (Some(c), Some(_)) if c >= 0x80 => close(2, 6, false),
        _ => at + 1,
    }
}
