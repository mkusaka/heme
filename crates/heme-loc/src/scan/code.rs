//! Code, plain text and block comments, 64 bytes at once.
//!
//! The lines of a block are counted by one addition: with the text and the line ends as bits, a
//! carry runs from any text to the end of its line. Only bytes that can start or end something are
//! looked at one by one, and what starts and ends within a line needs no change of the phase.
use super::{
    Cursor, Kind, Phase, Step, Str, byte_before, find, hashes_before, is_word_end, raw_hashes,
};
use crate::lang::flag::*;
use crate::lang::{Block as Comment, Line};
use crate::simd::{Set, WIDTH, since, text};
use heme_simd::U8x64;

/// The counts and the current line during the blocks, apart from the cursor so that they stay in
/// registers.
#[derive(Clone, Copy)]
pub(super) struct Tallies {
    pub code: u64,
    pub comments: u64,
    pub blanks: u64,
    pub line_lo: usize,
    pub seg_lo: usize,
    pub kind: Kind,
    pub prev: u8,
}

/// Where text and line ends are in a block.
#[derive(Clone, Copy)]
pub(super) struct Lines {
    /// Where the block starts.
    pub base: usize,
    pub ends: u64,
    pub text: u64,
}

impl Lines {
    #[inline(always)]
    pub fn new(b: U8x64, base: usize) -> Lines {
        Lines {
            base,
            ends: b.eq(b'\n').bitmask(),
            text: text(b),
        }
    }
}

impl Tallies {
    /// At least a comment.
    #[inline(always)]
    pub fn mark_comment(&mut self) {
        self.kind = self.kind.max(Kind::Comment);
    }

    #[inline(always)]
    pub fn mark_code(&mut self) {
        self.kind = Kind::Code;
    }

    /// Starts a line at `at`.
    #[inline(always)]
    fn start_line(&mut self, at: usize) {
        self.kind = Kind::Start;
        self.line_lo = at;
        self.seg_lo = at;
        self.prev = b' ';
    }

    /// Ends a line that is not blank.
    #[inline(always)]
    fn end_line(&mut self, next: usize) {
        if self.kind == Kind::Code {
            self.code += 1;
        } else {
            self.comments += 1;
        }
        self.start_line(next);
    }

    /// Counts the lines of `from..to` in a block, which has only code or, if `COMMENT`, only the
    /// inside of a comment.
    #[inline(always)]
    pub fn span<const COMMENT: bool>(&mut self, l: &Lines, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let len = to - from;
        let keep = u64::MAX >> (WIDTH - len);
        let (ends, text) = (l.ends >> from & keep, l.text >> from & keep);
        let shown = if COMMENT { Kind::Comment } else { Kind::Code };
        let open = u64::from(self.kind >= shown);
        // From any text a carry runs up to the end of the line and stays there.
        let (sum, over) = text.overflowing_add(!ends);
        let (sum, more) = sum.overflowing_add(open);
        let carry = over || more;
        let mut filled = u64::from((sum & ends).count_ones());
        let mut blank = u64::from(ends.count_ones()) - filled;
        if ends != 0 {
            let first = ends & ends.wrapping_neg();
            if COMMENT && self.kind == Kind::Code {
                self.code += 1;
                filled -= 1;
            } else if !COMMENT && self.kind == Kind::Comment && sum & first == 0 {
                self.comments += 1;
                blank -= 1;
            }
            let start = l.base + from + WIDTH - ends.leading_zeros() as usize;
            let kind = if ends >> (len - 1) == 1 {
                Kind::Start
            } else {
                Kind::Blank
            };
            self.start_line(start);
            self.kind = if carry { shown } else { kind };
        } else if carry {
            self.kind = self.kind.max(shown);
        } else {
            self.kind = self.kind.max(Kind::Blank);
        }
        if COMMENT {
            self.comments += filled;
        } else {
            self.code += filled;
        }
        self.blanks += blank;
    }
}

/// How a quoted text that starts in a block goes on.
enum Quoted {
    /// It ends in the block, before this place.
    Block(usize),
    /// It ends behind the block, before this place in the text.
    Line(usize),
    /// It is still open at this place in the text, where a line or the chunk ends.
    Open(usize),
    Binary,
}

/// Follows the text after the quote `q` at `at` in the block up to its end on the same line.
#[inline(always)]
fn quoted(d: &[u8], b: U8x64, l: &Lines, at: usize, q: u8, escapes: bool) -> Quoted {
    let mut next = l.base + WIDTH;
    if at + 1 < WIDTH {
        let quotes = b.eq(q).bitmask();
        let slashes = if escapes { b.eq(b'\\').bitmask() } else { 0 };
        let all = quotes | slashes | l.ends;
        let mut from = at + 1;
        loop {
            let rest = since(all, from);
            if rest == 0 {
                break;
            }
            let hit = rest.trailing_zeros() as usize;
            if quotes >> hit & 1 != 0 {
                return Quoted::Block(hit + 1);
            }
            if slashes >> hit & 1 != 0 {
                if hit + 1 < WIDTH {
                    if l.ends >> (hit + 1) & 1 == 0 {
                        from = hit + 2;
                        continue;
                    }
                } else if d.get(next).is_some_and(|b| !matches!(b, 0 | b'\n')) {
                    next += 1;
                    break;
                }
            }
            return Quoted::Open(l.base + hit);
        }
    }
    while next < d.len() {
        let hit = if escapes {
            find(d, next, [0, b'\n', q, b'\\'])
        } else {
            find(d, next, [0, b'\n', q])
        };
        match d.get(hit) {
            Some(b) if *b == q => return Quoted::Line(hit + 1),
            Some(0) => return Quoted::Binary,
            Some(b'\\') if escapes && d.get(hit + 1).is_some_and(|b| !matches!(b, 0 | b'\n')) => {
                next = hit + 2;
            }
            _ => return Quoted::Open(hit),
        }
    }
    Quoted::Open(d.len())
}

impl Cursor<'_> {
    pub(super) fn tallies(&self) -> Tallies {
        Tallies {
            code: self.code,
            comments: self.comments,
            blanks: self.blanks,
            line_lo: self.line_lo,
            seg_lo: self.seg_lo,
            kind: self.st.kind,
            prev: self.st.prev,
        }
    }

    pub(super) fn take_tallies(&mut self, t: &Tallies, i: usize) {
        self.i = i;
        self.code = t.code;
        self.comments = t.comments;
        self.blanks = t.blanks;
        self.line_lo = t.line_lo;
        self.seg_lo = t.seg_lo;
        self.st.kind = t.kind;
        self.st.prev = t.prev;
    }

    /// Languages without comments: a line is blank or code. At least one block is left.
    #[inline(never)]
    pub(super) fn plain_blocks(&mut self) -> Step {
        let d = self.c.d;
        let mut t = self.tallies();
        let mut i = self.i;
        while i + WIDTH <= d.len() {
            let b = U8x64::load(d, i);
            if b.eq(0).any() {
                return Step::Binary;
            }
            let ends = b.eq(b'\n').bitmask();
            if ends != 0 || t.kind != Kind::Code {
                let text = text(b);
                t.span::<false>(
                    &Lines {
                        base: i,
                        ends,
                        text,
                    },
                    0,
                    WIDTH,
                );
            }
            i += WIDTH;
        }
        self.take_tallies(&t, i);
        self.line_lo = i;
        self.seg_lo = i;
        self.st.prev = b' ';
        Step::Go
    }

    /// The inside of `/* */`. Only `*/` and, where comments nest, `/*` matter, but not the many
    /// stars and slashes alone.
    #[inline(never)]
    pub(super) fn comment_blocks(&mut self) -> Step {
        let d = self.c.d;
        let nested = self.c.has(NEST);
        let Phase::Block { mut depth } = self.st.phase else {
            return Step::Pass;
        };
        let mut t = self.tallies();
        let mut i = self.i;
        let mut closed = false;
        'blocks: while i + WIDTH <= d.len() {
            let b = U8x64::load(d, i);
            if b.eq(0).any() {
                return Step::Binary;
            }
            let (stars, slashes) = (b.eq(b'*').bitmask(), b.eq(b'/').bitmask());
            let next = d.get(i + WIDTH);
            let last = 1 << (WIDTH - 1);
            let then = |set: u64, b: u8| set >> 1 | if next == Some(&b) { last } else { 0 };
            let closes = stars & then(slashes, b'/');
            let opens = if nested {
                slashes & then(stars, b'*')
            } else {
                0
            };
            let mut tokens = closes | opens;
            if next.is_none() {
                // It can be the first half of something.
                tokens |= (stars | if nested { slashes } else { 0 }) & last;
            }
            let ends = b.eq(b'\n').bitmask();
            if tokens == 0 && ends == 0 && t.kind >= Kind::Comment {
                i += WIDTH;
                continue;
            }
            let l = Lines {
                base: i,
                ends,
                text: text(b),
            };
            let mut at = 0;
            let mut rest = tokens;
            while rest != 0 {
                let hit = rest.trailing_zeros() as usize;
                t.span::<true>(&l, at, hit);
                if i + hit + 1 >= d.len() {
                    i += hit;
                    break 'blocks;
                }
                t.mark_comment();
                at = hit + 2;
                if closes >> hit & 1 != 0 {
                    t.seg_lo = i + at;
                    if depth <= 1 {
                        i += at;
                        closed = true;
                        break 'blocks;
                    }
                    depth -= 1;
                } else {
                    depth = depth.saturating_add(1);
                }
                rest = since(tokens, at);
            }
            t.span::<true>(&l, at, WIDTH);
            i += at.max(WIDTH);
        }
        self.take_tallies(&t, i);
        if closed {
            self.st.phase = Phase::Code;
            Step::Go
        } else {
            self.st.phase = Phase::Block { depth };
            Step::Pass
        }
    }

    /// Code of most languages, up to `limit`. Comments, strings and characters that end on their
    /// line are handled here. Passes where the general rules have to decide.
    #[inline(never)]
    pub(super) fn code_blocks(&mut self, limit: usize, stops: &Set) -> Step {
        let c = self.c;
        let d = c.d;
        let end = c.end();
        let double = c.has(DQ) && !c.has(DQ_RAW);
        let single = c.has(SQ) && !c.has(SQ_NO_IDENT);
        let triple = c.has(TRIPLE);
        let mut t = self.tallies();
        let mut i = self.i;
        let mut next = None;
        'blocks: while i + WIDTH <= limit {
            let b = U8x64::load(d, i);
            let tokens = stops.hits(b);
            let l = Lines::new(b, i);
            if tokens == 0 {
                t.span::<false>(&l, 0, WIDTH);
                i += WIDTH;
                continue;
            }
            if b.eq(0).any() {
                return Step::Binary;
            }
            let mut at = 0;
            let mut rest = tokens;
            while rest != 0 {
                let from = rest.trailing_zeros() as usize;
                t.span::<false>(&l, at, from);
                let hit = i + from;
                let byte = d[hit];
                let then = c.at(hit + 1);
                if byte == b'\\' && c.has(CODE_ESC) {
                    if from + 1 == WIDTH {
                        i = hit;
                        break 'blocks;
                    }
                    at = from + 2;
                    if then == Some(b'\n') {
                        t.code += 1;
                        t.start_line(i + at);
                    } else {
                        t.mark_code();
                        t.seg_lo = i + at;
                    }
                    rest = since(tokens, at);
                    continue;
                }
                if byte == c.open {
                    let star = then == Some(b'*');
                    if c.spec.block == Comment::SlashStar && star {
                        t.mark_comment();
                        if !c.has(NEST) {
                            let closes = b.eq(b'*').bitmask() & b.eq(b'/').bitmask() >> 1;
                            let closes = since(closes, from + 2);
                            if closes != 0 {
                                let close = closes.trailing_zeros() as usize;
                                t.span::<true>(&l, from + 2, close);
                                t.mark_comment();
                                at = close + 2;
                                t.seg_lo = i + at;
                                rest = since(tokens, at);
                                continue;
                            }
                        }
                        i = hit + 2;
                        next = Some(Phase::Block { depth: 1 });
                        break 'blocks;
                    }
                    let opens = match c.spec.block {
                        Comment::None => false,
                        Comment::SlashStar => then.is_none(),
                        Comment::BraceDash => matches!(then, None | Some(b'-')),
                        Comment::ParenStar => then.is_none() || star,
                        Comment::Html | Comment::Lua => true,
                    };
                    if opens {
                        i = hit;
                        break 'blocks;
                    }
                }
                if byte == c.line_lead {
                    let comment = match c.spec.line {
                        Line::None => false,
                        Line::Semi | Line::Percent => true,
                        Line::Hash => {
                            !c.has(HASH_WORD) || is_word_end(byte_before(d, hit, t.line_lo, t.prev))
                        }
                        Line::Slash | Line::Dash if then.is_none() => {
                            i = hit;
                            break 'blocks;
                        }
                        Line::Slash | Line::Dash => then == Some(byte),
                    };
                    if comment {
                        let end_of_line = since(l.ends, from + 1);
                        if end_of_line != 0 {
                            at = end_of_line.trailing_zeros() as usize + 1;
                            t.end_line(i + at);
                            rest = since(tokens, at);
                            continue;
                        }
                        let nl = find(d, i + WIDTH, [0, b'\n']);
                        match c.at(nl) {
                            None => {
                                t.mark_comment();
                                i = end;
                                next = Some(Phase::LineComment);
                                break 'blocks;
                            }
                            Some(0) => return Step::Binary,
                            Some(_) => {}
                        }
                        i = nl + 1;
                        t.end_line(i);
                        continue 'blocks;
                    }
                }
                if byte == c.line_lead || byte == c.open {
                    t.mark_code();
                    at = from + 1;
                    rest &= rest - 1;
                    continue;
                }
                if byte == b'\'' && c.has(CHAR) && !single {
                    let len = match d[hit + 1..] {
                        [a, b'\'', ..] if !matches!(a, b'\\' | b'\'' | b'\n' | 0) => 3,
                        [b'\\', a, b'\'', ..] if !matches!(a, b'\n' | 0) => 4,
                        _ => {
                            i = hit;
                            break 'blocks;
                        }
                    };
                    t.mark_code();
                    t.seg_lo = hit + len;
                    if from + len >= WIDTH {
                        i = hit + len;
                        continue 'blocks;
                    }
                    at = from + len;
                    rest = since(tokens, at);
                    continue;
                }
                let (mode, tripled, escapes) = match byte {
                    b'"' if double => (Str::Double, Str::TripleDouble, true),
                    b'\'' if single => (Str::Single, Str::TripleSingle, !c.has(SQ_RAW)),
                    b'`' if c.has(BT) => (Str::Backtick, Str::Backtick, !c.has(BT_RAW)),
                    _ => {
                        i = hit;
                        break 'blocks;
                    }
                };
                if mode == Str::Double {
                    let before = hit > t.seg_lo;
                    if c.has(RAW_HASH)
                        && before
                        && let Some(hashes) = raw_hashes(d, t.seg_lo, t.line_lo, t.prev, hit)
                    {
                        t.mark_code();
                        if hashes == 1
                            && let Some(close) = raw_close(d, hit + 1)
                        {
                            i = close;
                            t.seg_lo = i;
                            continue 'blocks;
                        }
                        i = hit + 1;
                        self.st.hashes = hashes;
                        next = Some(Phase::Str(Str::RawHash));
                        break 'blocks;
                    }
                    if c.has(SWIFT_RAW) && hashes_before(d, t.seg_lo, hit) > 0
                        || c.has(CPP_RAW) && before && d[hit - 1] == b'R'
                    {
                        i = hit;
                        break 'blocks;
                    }
                }
                if triple && mode != Str::Backtick {
                    match d[hit + 1..] {
                        [a, b, ..] if a == byte && b == byte => {
                            t.mark_code();
                            i = hit + 3;
                            next = Some(Phase::Str(tripled));
                            break 'blocks;
                        }
                        [_, _, ..] => {}
                        _ => {
                            i = hit;
                            break 'blocks;
                        }
                    }
                }
                t.mark_code();
                match quoted(d, b, &l, from, byte, escapes) {
                    Quoted::Block(close) => {
                        at = close;
                        t.seg_lo = i + at;
                        rest = since(tokens, at);
                    }
                    Quoted::Line(close) => {
                        i = close;
                        t.seg_lo = i;
                        continue 'blocks;
                    }
                    Quoted::Open(open) => {
                        i = open;
                        next = Some(Phase::Str(mode));
                        break 'blocks;
                    }
                    Quoted::Binary => return Step::Binary,
                }
            }
            t.span::<false>(&l, at, WIDTH);
            i += at.max(WIDTH);
        }
        self.take_tallies(&t, i);
        match next {
            Some(phase) => {
                self.st.phase = phase;
                Step::Go
            }
            None => Step::Pass,
        }
    }
}

/// The end of a raw string with one `#` that ends on its line.
fn raw_close(d: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let hit = find(d, at, [0, b'\n', b'"']);
        match d[hit..] {
            [b'"', b'#', ..] => return Some(hit + 2),
            [b'"', ..] => at = hit + 1,
            _ => return None,
        }
    }
}
