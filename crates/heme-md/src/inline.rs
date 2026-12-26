//! Inline structure: one lexical pass over the text produces tokens, then a pass over the
//! delimiter runs resolves emphasis inside each link's scope.
use crate::Flavor;
use crate::autolink::{self, Auto, AutoKind, bare_next, bare_next_from};
use crate::bytes::*;
use crate::entity;
use crate::raw::{self, RawScan};
use crate::reference::{Origin, RefBook, Target, inline_target};
use crate::simd::{V16, load32, tz};
use crate::unicode::flank_byte;
use crate::url;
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
    // One variant per kind keeps a token at 24 bytes.
    AutoUri(usize, usize),
    /// An angle URI whose character references were decoded.
    AutoUriPool(usize, usize),
    AutoEmail(usize, usize),
    AutoAddress(usize, usize),
    AutoWww(usize, usize),
    Open(usize),
    Close(usize),
    Break {
        hard: bool,
    },
    Delim(usize),
}

impl Tok {
    fn auto(a: Auto) -> Tok {
        let (st, en) = (a.st, a.en());
        match a.kind() {
            AutoKind::Uri => Tok::AutoUri(st, en),
            AutoKind::Email => Tok::AutoEmail(st, en),
            AutoKind::Address => Tok::AutoAddress(st, en),
            AutoKind::Www => Tok::AutoWww(st, en),
        }
    }
}

const NONE: usize = usize::MAX;
/// Heads of one-tag lists, so that a run paired once never touches `Inline::tags`.
const ONE_EM: usize = usize::MAX - 3;
const ONE_STRONG: usize = usize::MAX - 2;
const ONE_DEL: usize = usize::MAX - 1;

#[inline(always)]
fn one(tag: Tag) -> usize {
    match tag {
        Tag::Em => ONE_EM,
        Tag::Strong => ONE_STRONG,
        Tag::Del => ONE_DEL,
    }
}

/// The tag of a one-tag list head.
#[inline(always)]
fn single(head: usize) -> Option<Tag> {
    match head {
        ONE_EM => Some(Tag::Em),
        ONE_STRONG => Some(Tag::Strong),
        ONE_DEL => Some(Tag::Del),
        _ => None,
    }
}

/// Node of a longer tag list.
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

/// Finds the closer of a backtick run. The first miss arms a table for the whole text, so
/// unmatched runs stay linear.
#[derive(Default)]
pub enum TickScan {
    #[default]
    Direct,
    Missed,
    Built(Vec<usize>),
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
    #[inline]
    pub fn closer(&mut self, s: &[u8], at: usize, n: usize) -> Option<usize> {
        if let TickScan::Direct = self {
            let hit = find_tick_run(s, at + n, n);
            if hit.is_none() {
                *self = TickScan::Missed;
            }
            return hit;
        }
        if let TickScan::Missed = self {
            *self = TickScan::Built(tick_table(s));
        }
        match self {
            TickScan::Built(table) => table.get(at).copied().filter(|v| *v != NONE),
            _ => None,
        }
    }
}

/// For each run of backticks, the next run of the same length.
#[cold]
fn tick_table(s: &[u8]) -> Vec<usize> {
    let mut next = vec![NONE; s.len()];
    let mut last: HashMap<usize, usize> = HashMap::new();
    let mut i = s.len();
    while i > 0 {
        if s[i - 1] != b'`' {
            i -= 1;
            continue;
        }
        let end = i;
        while i > 0 && s[i - 1] == b'`' {
            i -= 1;
        }
        let len = end - i;
        if let Some(found) = last.get(&len) {
            next[i] = *found;
        }
        // A backslash can take the first tick of an opener, never of a closer.
        if len > 1
            && i > 0
            && s[i - 1] == b'\\'
            && let Some(found) = last.get(&(len - 1))
        {
            next[i + 1] = *found;
        }
        last.insert(len, i);
    }
    next
}

/// Openers available to a closer. Besides the global order there is one stack per class:
/// `*` and `_` by (length mod 3, can close), which makes the rule of three an O(1) lookup, and
/// `~` by length. `live` has a bit for each class that is not empty.
#[derive(Default)]
struct OpenerStack {
    all: Vec<usize>,
    floors: Vec<usize>,
    class: [Vec<usize>; 12],
    live: u32,
}

const M0: usize = 0;
const M1_OPEN: usize = 1;
const M1_BOTH: usize = 2;
const M2_OPEN: usize = 3;
const M2_BOTH: usize = 4;
const TILDE: usize = 10;

impl OpenerStack {
    fn clear(&mut self) {
        if !self.all.is_empty() || !self.floors.is_empty() {
            self.floors.clear();
            self.cut(0);
        }
    }

    #[inline]
    fn push(&mut self, d: &Delim, slot: usize) {
        let base = if d.ch == b'_' { 5 } else { 0 };
        let class = if d.ch == b'~' {
            TILDE + usize::from(d.orig_len != 1)
        } else {
            match (d.orig_len % 3, d.can_close) {
                (0, _) => base + M0,
                (1, false) => base + M1_OPEN,
                (1, true) => base + M1_BOTH,
                (_, false) => base + M2_OPEN,
                (_, true) => base + M2_BOTH,
            }
        };
        self.class[class].push(self.all.len());
        self.live |= 1 << class;
        self.all.push(slot);
    }

    #[inline]
    fn find(&self, d: &Delim) -> Option<usize> {
        let top = |c: usize| {
            if self.live >> c & 1 == 0 {
                return None;
            }
            self.class[c].last().copied()
        };
        if d.ch == b'~' {
            return top(TILDE + usize::from(d.orig_len != 1));
        }
        let base = if d.ch == b'_' { 5 } else { 0 };
        if self.live >> base & 31 == 0 {
            return None;
        }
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

    #[inline]
    fn cut(&mut self, len: usize) {
        if self.all.len() > len {
            self.cut_classes(len);
        }
    }

    fn cut_classes(&mut self, len: usize) {
        self.all.truncate(len);
        let mut live = self.live;
        while live != 0 {
            let c = tz(live);
            live &= live - 1;
            let v = &mut self.class[c];
            while v.last().is_some_and(|i| *i >= len) {
                v.pop();
            }
            if v.is_empty() {
                self.live &= !(1 << c);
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

#[inline(always)]
pub fn is_punct(b: u8) -> bool {
    b.is_ascii_punctuation()
}

/// (can open, can close) for the run `s[i..i + n]`.
#[inline(always)]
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
#[inline(always)]
pub fn code_span(raw: &[u8]) -> &[u8] {
    let pad = |b: &u8| *b == b' ' || *b == b'\n';
    match raw {
        [a, inner @ .., b] if pad(a) && pad(b) && !inner.iter().all(pad) => inner,
        _ => raw,
    }
}

/// The scanner stops at another `<`, so a run of unmatched openers stays linear.
#[inline]
fn angle_at(s: &[u8], at: usize, flavor: Flavor) -> Auto {
    let st = at + 1;
    let en = match memchr::memchr2(b'<', b'>', &s[st..]) {
        Some(k) if s[st + k] == b'>' => st + k,
        _ => return Auto::NONE,
    };
    let u = &s[st..en];
    let Some(kind) = autolink::angle_kind(u) else {
        return Auto::NONE;
    };
    if flavor == Flavor::Document
        && kind == AutoKind::Uri
        && [&b"https://"[..], b"http://", b"mailto:"]
            .iter()
            .any(|p| u.eq_ignore_ascii_case(p))
    {
        return Auto::NONE;
    }
    Auto::new(kind, st, en)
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

    /// Forgets the document's definitions, keeping scratch buffers.
    pub fn reset(&mut self) {
        self.refs.reset();
        self.brackets.clear();
        self.links.clear();
        self.toks.clear();
        self.delims.clear();
        self.tags.clear();
        self.openers.clear();
        self.pool.clear();
    }

    fn list(&self, head: usize) -> impl Iterator<Item = Tag> + '_ {
        let mut one = single(head);
        let mut i = head;
        std::iter::from_fn(move || {
            if let Some(tag) = one.take() {
                return Some(tag);
            }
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

    #[inline]
    pub fn dest<'a>(&'a self, s: &'a [u8], t: &Target) -> &'a [u8] {
        &self.target_bytes(s, t.origin)[t.dest.clone()]
    }

    /// Tokenizes `s`. Returns false, leaving no tokens, if it is plain text.
    pub fn parse(&mut self, s: &[u8]) -> bool {
        let bare = if self.flavor == Flavor::Gfm {
            bare_next(s, 0)
        } else {
            Auto::NONE
        };
        let first = find_special(s, 0, bare.st.min(s.len()));
        if first == s.len() {
            return false;
        }
        self.parse_rest(s, 0, first, bare, None);
        true
    }

    #[inline(always)]
    fn push_src(&mut self, run: &mut TextRun, s: &[u8], st: usize, en: usize) {
        if st >= en {
            return;
        }
        match *run {
            TextRun::Empty => *run = TextRun::Src(st, en),
            TextRun::Src(a, b) if b == st => *run = TextRun::Src(a, en),
            _ => self.push_pool(run, s, st, en),
        }
    }

    fn push_pool(&mut self, run: &mut TextRun, s: &[u8], st: usize, en: usize) {
        let a = self.open_pool(run, s);
        self.pool.extend_from_slice(&s[st..en]);
        *run = TextRun::Pool(a, self.pool.len());
    }

    /// Moves the pending run into the pool and returns where it starts there.
    #[inline]
    fn open_pool(&mut self, run: &TextRun, s: &[u8]) -> usize {
        let end = self.pool.len();
        match *run {
            TextRun::Pool(a, _) => return a,
            TextRun::Src(a, b) => self.pool.extend_from_slice(&s[a..b]),
            TextRun::Empty => {}
        }
        end
    }

    #[inline(always)]
    fn flush(&mut self, run: &mut TextRun) {
        match std::mem::replace(run, TextRun::Empty) {
            TextRun::Empty => {}
            TextRun::Src(a, b) => {
                if b > a {
                    self.toks.push(Tok::Text(a, b));
                }
            }
            TextRun::Pool(a, b) => {
                if b > a {
                    self.toks.push(Tok::TextPool(a, b));
                }
            }
        }
    }

    /// Tokenizes `s[from..]`, whose first special byte is at `first`. The whole text is needed
    /// because flanking still looks at the byte before `from`. The next bare autolink is either
    /// known as `bare`, or not looked at yet beyond its first candidate at `probe`.
    pub fn parse_rest(
        &mut self,
        s: &[u8],
        from: usize,
        first: usize,
        bare: Auto,
        probe: Option<usize>,
    ) {
        let n = s.len();
        let mut bare = bare;
        // `n` stands for "no unresolved candidate".
        let mut probe = probe.unwrap_or(n);
        let mut probe_from = from;
        let mut stop = if probe < n {
            autolink::min_start(s, from, probe)
        } else {
            bare.st.min(n)
        };
        self.toks.clear();
        self.delims.clear();
        self.tags.clear();
        self.pool.clear();
        self.brackets.clear();
        self.links.clear();
        if n >= 64 {
            self.toks.reserve((n >> 3).min(64));
        }
        let mut ticks = TickScan::Direct;
        let mut raw = RawScan::new();
        let mut cursor = SpecialCursor::default();
        let mut last_link = 0;
        let mut paren = 0;
        let mut run = TextRun::Empty;
        self.push_src(&mut run, s, from, first);
        let mut i = first;
        while i < n {
            if stop < i {
                if probe < n && probe >= i {
                    probe_from = i;
                    stop = autolink::min_start(s, i, probe);
                } else {
                    probe = n;
                    bare = bare_next(s, i);
                    stop = bare.st.min(n);
                }
            }
            if i != first {
                let hit = cursor.next(s, i, stop);
                self.push_src(&mut run, s, i, hit);
                i = hit;
            }
            if i >= n {
                break;
            }
            if i == stop && probe < n {
                bare = bare_next_from(s, probe_from, probe);
                probe = n;
                stop = bare.st.min(n);
                if i != stop {
                    continue;
                }
            }
            if i == stop && bare.is_some() {
                // A bare URL inside a label cannot swallow the closing bracket.
                if self.brackets.is_empty() {
                    let a = autolink::bare_finish(s, bare);
                    self.flush(&mut run);
                    self.toks.push(Tok::auto(a));
                    i = a.en();
                } else {
                    bare = bare_next(s, bare.en());
                    stop = bare.st.min(n);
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
                    if i >= paren && probe >= n && !bare.is_some() && self.refs.is_empty() {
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
                    // The `&` and the plain text after it stay one run.
                    literal = cursor.next(s, i + 1, stop) - i;
                }
                b'<' => {
                    let a = angle_at(s, i, self.flavor);
                    if a.is_some() {
                        self.flush(&mut run);
                        let tok = self.angle_token(s, a);
                        self.toks.push(tok);
                        i = a.en() + 1;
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
        let raw = &s[a.st..a.en()];
        if a.kind() != AutoKind::Uri {
            return Tok::auto(a);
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
            return Tok::auto(a);
        }
        self.pool.extend_from_slice(&raw[seg..]);
        Tok::AutoUriPool(start, self.pool.len())
    }

    /// Reserves one literal token per opener, so a failed match needs no rollback.
    #[inline]
    fn push_brackets(&mut self, s: &[u8], from: usize, prior_link: usize) -> usize {
        let image = s[from] == b'!';
        let step = if image { 2 } else { 1 };
        let first = self.toks.len();
        let mut end = from + step;
        while end + step <= s.len() && s[end] == s[from] && s[end + step - 1] == b'[' {
            end += step;
        }
        if end > from + step {
            // Room for the label, its close and the text after it as well.
            self.toks.reserve((end - from) / step + 3);
        }
        let mut i = from;
        while i < end {
            self.toks.push(Tok::Text(i, i + step));
            i += step;
        }
        self.brackets.push(Bracket {
            at: end - 1,
            token: self.toks.len() - 1,
            first,
            image,
            prior_link,
        });
        end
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
        let paren = s.get(at + 1) == Some(&b'(');
        if !image && paren && s.get(at + 2).is_some_and(|b| *b != b'<') {
            let dest = at + 2;
            let (end, verbatim) = simple_dest(s, dest);
            if s.get(end) == Some(&b')') {
                self.flush(run);
                *last_link = at;
                let slot = self.links.len();
                self.links.push(Link {
                    image: false,
                    target: Target {
                        origin: Origin::Source,
                        dest: dest..end,
                        title: None,
                        safe: url::is_safe(&s[dest..end]),
                        verbatim,
                    },
                });
                self.toks[token] = Tok::Open(slot);
                self.toks.push(Tok::Close(slot));
                return Some(end + 1);
            }
        }
        let direct = if paren {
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
        let mut pending = NONE;
        if self.links.is_empty() {
            // Without links the runs already are in token order and in one scope.
            for slot in 0..self.delims.len() {
                self.resolve_delim(slot, 0, &mut pending);
            }
            return;
        }
        let mut floor = 0;
        for i in 0..self.toks.len() {
            match self.toks[i] {
                Tok::Delim(slot) => self.resolve_delim(slot, floor, &mut pending),
                Tok::Open(_) => {
                    self.push_pending(&mut pending);
                    self.openers.floors.push(floor);
                    floor = self.openers.all.len();
                }
                Tok::Close(_) => {
                    self.push_pending(&mut pending);
                    self.openers.cut(floor);
                    floor = self.openers.floors.pop().unwrap_or(0);
                }
                _ => {}
            }
        }
    }

    #[inline(always)]
    fn push_pending(&mut self, pending: &mut usize) {
        let slot = std::mem::replace(pending, NONE);
        if slot != NONE {
            self.openers.push(&self.delims[slot], slot);
        }
    }

    /// `pending` is an opener that has not reached the stacks yet: most are closed by the very
    /// next run of the same length.
    #[inline(always)]
    fn resolve_delim(&mut self, slot: usize, floor: usize, pending: &mut usize) {
        let d = self.delims[slot];
        if *pending != NONE {
            let o = &self.delims[*pending];
            if d.can_close && o.ch == d.ch && o.orig_len == d.orig_len {
                let opener = std::mem::replace(pending, NONE);
                return self.pair(opener, slot, d.orig_len);
            }
            self.push_pending(pending);
        }
        let min = if d.ch == b'~' && d.orig_len > 1 { 2 } else { 1 };
        if d.can_close && self.openers.all.len() > floor {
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
        let left = self.delims[slot].literal;
        if d.can_open && left >= min {
            if d.orig_len <= 2 && left == d.orig_len {
                *pending = slot;
            } else {
                self.openers.push(&d, slot);
            }
        }
    }

    #[inline(always)]
    fn pair(&mut self, opener: usize, closer: usize, used: usize) {
        let tag = match (self.delims[closer].ch, used) {
            (b'~', _) => Tag::Del,
            (_, 2) => Tag::Strong,
            _ => Tag::Em,
        };
        let o = &mut self.delims[opener];
        o.literal -= used;
        if o.opens == NONE {
            o.opens = one(tag);
        } else {
            self.prepend_open(opener, tag);
        }
        let c = &mut self.delims[closer];
        c.literal -= used;
        if c.closes == NONE {
            c.closes = one(tag);
        } else {
            self.append_close(closer, tag);
        }
    }

    fn node(&mut self, tag: Tag, next: usize) -> usize {
        self.tags.push(TagNode { tag, next });
        self.tags.len() - 1
    }

    /// Later pairs are the outer ones, so their tag opens first.
    #[cold]
    fn prepend_open(&mut self, opener: usize, tag: Tag) {
        let old = self.delims[opener].opens;
        let next = match single(old) {
            Some(first) => self.node(first, NONE),
            None => old,
        };
        self.delims[opener].opens = self.node(tag, next);
    }

    #[cold]
    fn append_close(&mut self, closer: usize, tag: Tag) {
        let last = self.node(tag, NONE);
        if let Some(first) = single(self.delims[closer].closes) {
            self.delims[closer].closes = self.node(first, last);
        } else {
            let tail = self.delims[closer].closes_tail;
            self.tags[tail].next = last;
        }
        self.delims[closer].closes_tail = last;
    }
}

/// End of the longest destination at `from` without titles, escapes, references or nested
/// parentheses, and whether it can be written to an attribute unchanged.
#[inline]
fn simple_dest(s: &[u8], from: usize) -> (usize, bool) {
    let stops = |b: u8| matches!(b, 0..=32 | b'&' | b'(' | b')' | b'\\' | 127..);
    let mut i = from;
    let mut verbatim = true;
    while s.len() - i >= 32 {
        let v = load32(s, i);
        let stop = v
            .map(|v| {
                // `(` and `)` differ only in their lowest bit.
                let paren = v.and(V16::splat(0xfe)).eq(V16::splat(b'('));
                not_ascii(v, 33)
                    .or(v.eq(V16::splat(b'&')).or(v.eq(V16::splat(b'\\'))))
                    .or(paren)
            })
            .mask();
        let bad = v.map(url::unsafe_lanes).mask();
        if stop != 0 {
            let k = tz(stop);
            return (i + k, verbatim && bad & ((1 << k) - 1) == 0);
        }
        verbatim &= bad == 0;
        i += 32;
    }
    while i < s.len() && !stops(s[i]) {
        verbatim &= url::is_verbatim(s[i]);
        i += 1;
    }
    (i, verbatim)
}

/// Drops the blanks before a line feed; two literal spaces make the break hard.
#[inline]
fn line_break(run: &mut TextRun, s: &[u8], at: usize) -> bool {
    let mut i = at;
    while i > 0 && s[i - 1] != b'\n' && is_wide_space(s[i - 1]) {
        i -= 1;
    }
    let n = at - i;
    if n > 0 {
        match run {
            TextRun::Src(_, en) | TextRun::Pool(_, en) => *en = en.saturating_sub(n),
            TextRun::Empty => {}
        }
    }
    n >= 2 && s[at - 1] == b' ' && s[at - 2] == b' '
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_stay_small() {
        assert_eq!(size_of::<Tok>(), 24);
        assert_eq!(size_of::<Auto>(), 16);
    }

    #[test]
    fn simple_destinations() {
        for pad in 0..70 {
            let head = "a".repeat(pad);
            for (rest, end, verbatim) in [
                (")", 0, true),
                ("\"b)", 2, false),
                ("%20;)\"", 4, true),
                (" x", 0, true),
                ("(x)", 0, true),
                ("é)", 0, true),
                ("", 0, true),
            ] {
                let s = format!("{head}{rest}{}", "\"".repeat(pad % 40));
                let got = simple_dest(s.as_bytes(), 0);
                if !rest.is_empty() {
                    assert_eq!(got, (pad + end, verbatim), "{s}");
                }
            }
        }
    }
}
