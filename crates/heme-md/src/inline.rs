//! Inline structure: one lexical pass over the text produces tokens, then a pass over the
//! delimiter runs resolves emphasis inside each link's scope.
use crate::Flavor;
use crate::autolink::{self, Auto, AutoKind};
use crate::bytes::*;
use crate::entity;
use crate::raw::{self, RawScan};
use crate::reference::{Origin, RefBook, Target, inline_target};
use crate::unicode::flank_byte;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tag {
    Em,
    Strong,
    Del,
}

/// Spans index the source text, except in the `*Pool` variants.
#[derive(Clone, Copy, Debug)]
pub enum Tok {
    Text(usize, usize),
    TextPool(usize, usize),
    Code(usize, usize),
    Html(usize, usize),
    Auto(Auto),
    /// An angle URI whose character references were decoded.
    AutoPool(usize, usize),
    Open(usize),
    Close(usize),
    Break {
        hard: bool,
    },
    Delim(usize),
}

const NONE: usize = usize::MAX;

/// A linked list of tags; most runs carry at most one.
#[derive(Clone, Copy)]
struct TagNode {
    tag: Tag,
    next: usize,
}

#[derive(Clone, Copy)]
pub struct Delim {
    pub ch: u8,
    /// Characters of the run that stay literal text.
    pub literal: usize,
    can_open: bool,
    can_close: bool,
    orig_len: usize,
    opens: usize,
    closes: usize,
    closes_tail: usize,
}

struct Bracket {
    at: usize,
    token: usize,
    /// Token of the first of a run of adjacent openers, which share this entry.
    first: usize,
    image: bool,
    prior_link: usize,
}

pub struct Link {
    pub image: bool,
    pub target: Target,
}

#[derive(Clone, Copy)]
enum TextRun {
    Empty,
    Src(usize, usize),
    Pool(usize, usize),
}

/// Finds the closer of a backtick run. The first miss builds a table for the whole text, so
/// unmatched runs stay linear.
#[derive(Default)]
pub struct TickScan {
    missed: bool,
    table: HashMap<usize, usize>,
    built: bool,
}

pub fn find_tick_run(s: &[u8], from: usize, want: usize) -> Option<usize> {
    let mut i = from;
    while let Some(k) = memchr::memchr(b'`', &s[i..]) {
        let n = run_len(s, i + k, b'`');
        if n == want {
            return Some(i + k);
        }
        i += k + n;
    }
    None
}

impl TickScan {
    pub fn closer(&mut self, s: &[u8], at: usize, n: usize) -> Option<usize> {
        if !self.missed {
            let hit = find_tick_run(s, at + n, n);
            self.missed = hit.is_none();
            return hit;
        }
        if !self.built {
            self.built = true;
            self.build(s);
        }
        self.table.get(&at).copied()
    }

    fn build(&mut self, s: &[u8]) {
        let mut last: HashMap<usize, usize> = HashMap::new();
        let mut i = s.len();
        while let Some(k) = memchr::memrchr(b'`', &s[..i]) {
            let end = k + 1;
            i = k;
            while i > 0 && s[i - 1] == b'`' {
                i -= 1;
            }
            let len = end - i;
            if let Some(found) = last.get(&len) {
                self.table.insert(i, *found);
            }
            // A backslash can take the first tick of an opener, never of a closer.
            if len > 1
                && i > 0
                && s[i - 1] == b'\\'
                && let Some(found) = last.get(&(len - 1))
            {
                self.table.insert(i + 1, *found);
            }
            last.insert(len, i);
        }
    }
}

/// Openers available to a closer. Besides the global order there is one stack per class:
/// `*` and `_` by (length mod 3, can close), which makes the rule of three an O(1) lookup, and
/// `~` by length.
#[derive(Default)]
struct OpenerStack {
    all: Vec<usize>,
    floors: Vec<usize>,
    class: [Vec<usize>; 12],
}

const M0: usize = 0;
const M1_OPEN: usize = 1;
const M1_BOTH: usize = 2;
const M2_OPEN: usize = 3;
const M2_BOTH: usize = 4;

impl OpenerStack {
    fn clear(&mut self) {
        self.all.clear();
        self.floors.clear();
        self.class.iter_mut().for_each(Vec::clear);
    }

    fn push(&mut self, d: &Delim, slot: usize) {
        let base = if d.ch == b'_' { 5 } else { 0 };
        let class = match (d.ch, d.orig_len % 3, d.can_close) {
            (b'~', ..) => 10 + usize::from(d.orig_len != 1),
            (_, 0, _) => base + M0,
            (_, 1, false) => base + M1_OPEN,
            (_, 1, true) => base + M1_BOTH,
            (_, _, false) => base + M2_OPEN,
            (_, _, true) => base + M2_BOTH,
        };
        self.class[class].push(self.all.len());
        self.all.push(slot);
    }

    fn find(&self, d: &Delim) -> Option<usize> {
        let top = |c: usize| self.class[c].last().copied();
        if d.ch == b'~' {
            return top(10 + usize::from(d.orig_len != 1));
        }
        let base = if d.ch == b'_' { 5 } else { 0 };
        let rem = d.orig_len % 3;
        let mut best = top(base + M0);
        if rem != 2 {
            best = best.max(top(base + M1_BOTH));
        }
        if rem != 2 || !d.can_open {
            best = best.max(top(base + M1_OPEN));
        }
        if rem != 1 {
            best = best.max(top(base + M2_BOTH));
        }
        if rem != 1 || !d.can_open {
            best = best.max(top(base + M2_OPEN));
        }
        best
    }

    fn cut(&mut self, len: usize) {
        if self.all.len() <= len {
            return;
        }
        self.all.truncate(len);
        for v in &mut self.class {
            while v.last().is_some_and(|i| *i >= len) {
                v.pop();
            }
        }
    }
}

/// Scratch storage reused across a document, plus its reference definitions.
pub struct Inline {
    pub flavor: Flavor,
    pub refs: RefBook,
    pub toks: Vec<Tok>,
    pub delims: Vec<Delim>,
    pub links: Vec<Link>,
    pub pool: Vec<u8>,
    tags: Vec<TagNode>,
    brackets: Vec<Bracket>,
    openers: OpenerStack,
}

pub fn is_punct(b: u8) -> bool {
    b.is_ascii_punctuation()
}

/// (can open, can close) for the run `s[i..i + n]`.
pub fn run_flanks(s: &[u8], i: usize, n: usize) -> (bool, bool) {
    let prev = if i > 0 { flank_byte(s, i - 1) } else { b' ' };
    let next = if i + n < s.len() {
        flank_byte(s, i + n)
    } else {
        b' '
    };
    let left = !is_space(next) && (!is_punct(next) || is_space(prev) || is_punct(prev));
    let right = !is_space(prev) && (!is_punct(prev) || is_space(next) || is_punct(next));
    if s[i] == b'_' {
        (
            left && (!right || is_punct(prev)),
            right && (!left || is_punct(next)),
        )
    } else {
        (left, right)
    }
}

/// Content of a code span without the one space or line feed stripped from each side.
pub fn code_span(raw: &[u8]) -> &[u8] {
    let pad = |b: &u8| *b == b' ' || *b == b'\n';
    match raw {
        [a, inner @ .., b] if pad(a) && pad(b) && !inner.iter().all(pad) => inner,
        _ => raw,
    }
}

/// The scanner stops at another `<`, so a run of unmatched openers stays linear.
fn angle_at(s: &[u8], at: usize, flavor: Flavor) -> Option<Auto> {
    let st = at + 1;
    let en = st + memchr::memchr2(b'<', b'>', &s[st..])?;
    if s[en] != b'>' {
        return None;
    }
    let u = &s[st..en];
    let kind = autolink::angle_kind(u)?;
    if flavor == Flavor::Document
        && [&b"https://"[..], b"http://", b"mailto:"]
            .iter()
            .any(|p| u.eq_ignore_ascii_case(p))
    {
        return None;
    }
    Some(Auto { kind, st, en })
}

impl Inline {
    pub fn new(flavor: Flavor) -> Self {
        Inline {
            flavor,
            refs: RefBook::default(),
            toks: vec![],
            delims: vec![],
            links: vec![],
            pool: vec![],
            tags: vec![],
            brackets: vec![],
            openers: OpenerStack::default(),
        }
    }

    fn list(&self, head: usize) -> impl Iterator<Item = Tag> + '_ {
        let mut i = head;
        std::iter::from_fn(move || {
            let node = self.tags.get(i)?;
            i = node.next;
            Some(node.tag)
        })
    }

    /// Tags closed by a run, in output order. They come before its literal characters.
    pub fn closes(&self, d: &Delim) -> impl Iterator<Item = Tag> + '_ {
        self.list(d.closes)
    }

    /// Tags opened by a run, in output order. They come after its literal characters.
    pub fn opens(&self, d: &Delim) -> impl Iterator<Item = Tag> + '_ {
        self.list(d.opens)
    }

    pub fn target_bytes<'a>(&'a self, s: &'a [u8], origin: Origin) -> &'a [u8] {
        match origin {
            Origin::Source => s,
            Origin::Paragraph => &self.pool,
            Origin::Document => &self.refs.bytes,
        }
    }

    pub fn dest<'a>(&'a self, s: &'a [u8], t: &Target) -> &'a [u8] {
        &self.target_bytes(s, t.origin)[t.dest.clone()]
    }

    /// Tokenizes `s`. Returns false, leaving no tokens, if it is plain text.
    pub fn parse(&mut self, s: &[u8]) -> bool {
        let bare = self.first_bare(s);
        let first = find_special(s, 0, bare.map_or(s.len(), |a| a.st));
        if first == s.len() {
            return false;
        }
        self.parse_rest(s, 0, first, bare);
        true
    }

    pub fn first_bare(&self, s: &[u8]) -> Option<Auto> {
        (self.flavor == Flavor::Gfm)
            .then(|| autolink::bare_next(s, 0))
            .flatten()
    }

    fn push_src(&mut self, run: &mut TextRun, s: &[u8], st: usize, en: usize) {
        if st >= en {
            return;
        }
        *run = match *run {
            TextRun::Empty => TextRun::Src(st, en),
            TextRun::Src(a, b) if b == st => TextRun::Src(a, en),
            _ => {
                let a = self.open_pool(run, s);
                self.pool.extend_from_slice(&s[st..en]);
                TextRun::Pool(a, self.pool.len())
            }
        };
    }

    /// Moves the pending run into the pool and returns where it starts there.
    fn open_pool(&mut self, run: &TextRun, s: &[u8]) -> usize {
        let end = self.pool.len();
        match *run {
            TextRun::Pool(a, _) => return a,
            TextRun::Src(a, b) => self.pool.extend_from_slice(&s[a..b]),
            TextRun::Empty => {}
        }
        end
    }

    fn flush(&mut self, run: &mut TextRun) {
        match std::mem::replace(run, TextRun::Empty) {
            TextRun::Src(a, b) if b > a => self.toks.push(Tok::Text(a, b)),
            TextRun::Pool(a, b) if b > a => self.toks.push(Tok::TextPool(a, b)),
            _ => {}
        }
    }

    /// Tokenizes `s[from..]`, whose first special byte is at `first`. The whole text is needed
    /// because flanking still looks at the byte before `from`.
    pub fn parse_rest(&mut self, s: &[u8], from: usize, first: usize, bare: Option<Auto>) {
        let n = s.len();
        let gfm = self.flavor == Flavor::Gfm;
        let mut bare = bare;
        self.toks.clear();
        self.delims.clear();
        self.tags.clear();
        self.pool.clear();
        self.brackets.clear();
        self.links.clear();
        let mut ticks = TickScan::default();
        let mut raw = RawScan::new();
        let mut last_link = 0;
        let mut paren = 0;
        let mut run = TextRun::Empty;
        self.push_src(&mut run, s, from, first);
        let mut i = first;
        while i < n {
            if gfm && bare.is_some_and(|a| a.st < i) {
                bare = autolink::bare_next(s, i);
            }
            let stop = bare.map_or(n, |a| a.st);
            let hit = if i == first {
                i
            } else {
                find_special(s, i, stop)
            };
            self.push_src(&mut run, s, i, hit);
            i = hit;
            if i >= n {
                break;
            }
            if let Some(a) = bare.filter(|a| a.st == i) {
                // A bare URL inside a label cannot swallow the closing bracket.
                if self.brackets.is_empty() {
                    let a = autolink::bare_finish(s, a);
                    self.flush(&mut run);
                    self.toks.push(Tok::Auto(a));
                    i = a.en;
                } else {
                    bare = autolink::bare_next(s, a.en);
                }
                continue;
            }
            let b = s[i];
            // Length of the literal text a byte falls back to.
            let mut literal = 1;
            match b {
                b'\\' => match s.get(i + 1) {
                    Some(b'\n') => {
                        self.flush(&mut run);
                        self.toks.push(Tok::Break { hard: true });
                        i += 2;
                        continue;
                    }
                    Some(c) if is_punct(*c) => {
                        let a = self.open_pool(&run, s);
                        self.pool.push(*c);
                        run = TextRun::Pool(a, self.pool.len());
                        i += 2;
                        continue;
                    }
                    _ => {}
                },
                b'`' => {
                    let len = run_len(s, i, b'`');
                    if let Some(end) = ticks.closer(s, i, len) {
                        self.flush(&mut run);
                        self.toks.push(Tok::Code(i + len, end));
                        i = end + len;
                        continue;
                    }
                    literal = len;
                }
                b'*' | b'_' | b'~' => {
                    let len = run_len(s, i, b);
                    literal = len;
                    let strike = match self.flavor {
                        Flavor::CommonMark => false,
                        Flavor::Gfm => len <= 2,
                        Flavor::Document => len >= 2,
                    };
                    if b != b'~' || strike {
                        let (can_open, can_close) = run_flanks(s, i, len);
                        if can_open || can_close {
                            self.flush(&mut run);
                            self.toks.push(Tok::Delim(self.delims.len()));
                            self.delims.push(Delim {
                                ch: b,
                                literal: len,
                                can_open,
                                can_close,
                                orig_len: len,
                                opens: NONE,
                                closes: NONE,
                                closes_tail: NONE,
                            });
                            i += len;
                            continue;
                        }
                    }
                }
                b'[' | b'!' if b == b'[' || s.get(i + 1) == Some(&b'[') => {
                    // Without definitions no opener after the last ')' can matter.
                    if i >= paren && bare.is_none() && self.refs.is_empty() {
                        paren = find(s, i, n, b')');
                    }
                    if paren == n {
                        literal = if b == b'[' { run_len(s, i, b) } else { 1 };
                    } else {
                        self.flush(&mut run);
                        i = self.push_brackets(s, i, last_link);
                        continue;
                    }
                }
                b']' if self.brackets.is_empty() => literal = run_len(s, i, b),
                b']' => {
                    if let Some(end) = self.close_bracket(s, i, &mut last_link, &mut run) {
                        i = end;
                        continue;
                    }
                }
                b'&' => {
                    if let Some((next, text)) = entity::lookup(s, i) {
                        let a = self.open_pool(&run, s);
                        text.push_to(&mut self.pool);
                        run = TextRun::Pool(a, self.pool.len());
                        i = next;
                        continue;
                    }
                }
                b'<' => {
                    if let Some(a) = angle_at(s, i, self.flavor) {
                        self.flush(&mut run);
                        let tok = self.angle_token(s, a);
                        self.toks.push(tok);
                        i = a.en + 1;
                        continue;
                    }
                    if let Some(end) = raw::inline_end(s, i, &mut raw) {
                        self.flush(&mut run);
                        self.toks.push(Tok::Html(i, end));
                        i = end;
                        continue;
                    }
                }
                b'\n' => {
                    let hard = line_break(&mut run, s, i);
                    self.flush(&mut run);
                    self.toks.push(Tok::Break { hard });
                    i += 1;
                    continue;
                }
                _ => {}
            }
            self.push_src(&mut run, s, i, i + literal);
            i += literal;
        }
        self.flush(&mut run);
        if self.delims.len() > 1 {
            self.resolve_delims();
        }
    }

    fn angle_token(&mut self, s: &[u8], a: Auto) -> Tok {
        let raw = &s[a.st..a.en];
        if a.kind != AutoKind::Uri {
            return Tok::Auto(a);
        }
        // Character references are decoded, backslashes are not.
        let start = self.pool.len();
        let mut seg = 0;
        let mut i = 0;
        while let Some(k) = memchr::memchr(b'&', &raw[i..]) {
            i += k;
            if let Some((next, text)) = entity::lookup(raw, i) {
                self.pool.extend_from_slice(&raw[seg..i]);
                text.push_to(&mut self.pool);
                seg = next;
                i = next;
            } else {
                i += 1;
            }
        }
        if seg == 0 {
            return Tok::Auto(a);
        }
        self.pool.extend_from_slice(&raw[seg..]);
        Tok::AutoPool(start, self.pool.len())
    }

    /// Reserves one literal token per opener, so a failed match needs no rollback.
    fn push_brackets(&mut self, s: &[u8], from: usize, prior_link: usize) -> usize {
        let image = s[from] == b'!';
        let unit: &[u8] = if image { b"![" } else { b"[" };
        let first = self.toks.len();
        let mut i = from;
        while s[i..].starts_with(unit) {
            self.toks.push(Tok::Text(i, i + unit.len()));
            i += unit.len();
        }
        self.brackets.push(Bracket {
            at: i - 1,
            token: self.toks.len() - 1,
            first,
            image,
            prior_link,
        });
        i
    }

    /// Tries to complete a link or image at `s[at] == ']'` and returns the offset after it.
    fn close_bracket(
        &mut self,
        s: &[u8],
        at: usize,
        last_link: &mut usize,
        run: &mut TextRun,
    ) -> Option<usize> {
        let top = self.brackets.last_mut()?;
        let (open, token, image, prior_link) = (top.at, top.token, top.image, top.prior_link);
        if top.token == top.first {
            self.brackets.pop();
        } else {
            top.at -= if image { 2 } else { 1 };
            top.token -= 1;
        }
        // Links do not nest: a completed one disables every older link opener.
        if !image && open < *last_link {
            return None;
        }
        let direct = if s.get(at + 1) == Some(&b'(') {
            inline_target(s, at + 1, &mut self.pool)
        } else {
            None
        };
        let (target, end) = match direct {
            Some(found) => found,
            None => self.refs.resolve(s, open, at)?,
        };
        self.flush(run);
        if !image {
            *last_link = at;
        } else {
            // The document flavor isolates links in a description from the text around it.
            if self.flavor == Flavor::Document {
                *last_link = prior_link;
            }
            // An image whose whole label is another image takes over that image's token.
            if let Some(Tok::Open(slot)) = self.toks.get(token + 1).copied()
                && self.links[slot].image
                && matches!(self.toks.last(), Some(Tok::Close(last)) if *last == slot)
            {
                self.links[slot].target = target;
                self.toks[token] = Tok::Open(slot);
                self.toks[token + 1] = Tok::Text(0, 0);
                return Some(end);
            }
        }
        let slot = self.links.len();
        self.links.push(Link { image, target });
        self.toks[token] = Tok::Open(slot);
        self.toks.push(Tok::Close(slot));
        Some(end)
    }

    fn resolve_delims(&mut self) {
        self.openers.clear();
        if self.links.is_empty() {
            for slot in 0..self.delims.len() {
                self.resolve_delim(slot, 0);
            }
            return;
        }
        let mut floor = 0;
        for i in 0..self.toks.len() {
            match self.toks[i] {
                Tok::Delim(slot) => self.resolve_delim(slot, floor),
                Tok::Open(_) => {
                    self.openers.floors.push(floor);
                    floor = self.openers.all.len();
                }
                Tok::Close(_) => {
                    self.openers.cut(floor);
                    floor = self.openers.floors.pop().unwrap_or(0);
                }
                _ => {}
            }
        }
    }

    fn resolve_delim(&mut self, slot: usize, floor: usize) {
        let d = self.delims[slot];
        let min = if d.ch == b'~' && d.orig_len > 1 { 2 } else { 1 };
        if d.can_close {
            while self.delims[slot].literal >= min
                && let Some(found) = self.openers.find(&d).filter(|f| *f >= floor)
            {
                let oi = self.openers.all[found];
                let have = self.delims[oi].literal;
                if have < min {
                    break;
                }
                let used = if have >= 2 && self.delims[slot].literal >= 2 {
                    2
                } else {
                    1
                };
                self.pair(oi, slot, used);
                let kept = usize::from(self.delims[oi].literal >= min);
                self.openers.cut(found + kept);
            }
        }
        if d.can_open && self.delims[slot].literal >= min {
            self.openers.push(&d, slot);
        }
    }

    fn pair(&mut self, opener: usize, closer: usize, used: usize) {
        let tag = match (self.delims[closer].ch, used) {
            (b'~', _) => Tag::Del,
            (_, 2) => Tag::Strong,
            _ => Tag::Em,
        };
        let open = self.tags.len();
        let close = open + 1;
        let o = &mut self.delims[opener];
        o.literal -= used;
        self.tags.push(TagNode { tag, next: o.opens });
        o.opens = open;
        self.tags.push(TagNode { tag, next: NONE });
        let c = &mut self.delims[closer];
        c.literal -= used;
        let tail = std::mem::replace(&mut c.closes_tail, close);
        if tail == NONE {
            c.closes = close;
        } else {
            self.tags[tail].next = close;
        }
    }
}

/// Drops the blanks before a line feed; two literal spaces make the break hard.
fn line_break(run: &mut TextRun, s: &[u8], at: usize) -> bool {
    let n = s[..at]
        .iter()
        .rev()
        .take_while(|b| is_wide_space(**b) && **b != b'\n')
        .count();
    match run {
        TextRun::Src(_, en) | TextRun::Pool(_, en) => *en = en.saturating_sub(n),
        TextRun::Empty => {}
    }
    n >= 2 && s[at - 1] == b' ' && s[at - 2] == b' '
}
