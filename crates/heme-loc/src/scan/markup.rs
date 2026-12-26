//! HTML and XML: quotes matter only inside tags, and scripts and styles are raw text.
use super::code::Lines;
use super::{Cursor, Kind, Phase, Step, Str, byte_before, find, has_text, is_ws};
use crate::simd::{WIDTH, any_of, since};
use heme_simd::U8x64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Markup {
    Text,
    Tag,
    OpenScript,
    OpenStyle,
    RawScript,
    RawStyle,
}

impl Markup {
    pub fn in_tag(self) -> bool {
        matches!(self, Markup::Tag | Markup::OpenScript | Markup::OpenStyle)
    }
    /// What follows the `>` of a tag.
    fn after_tag(self) -> Markup {
        match self {
            Markup::OpenScript => Markup::RawScript,
            Markup::OpenStyle => Markup::RawStyle,
            _ => Markup::Text,
        }
    }
}

/// Whether a quote after the byte `before` opens an attribute value.
fn opens_value(before: u8) -> bool {
    before == b'=' || is_ws(before)
}

/// Whether a text starts with something.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Found {
    No,
    /// It ends too early to tell.
    Incomplete,
    Yes,
}

/// Whether `d` starts with the tag `name`, in any case, and a byte that ends a tag name.
fn tag(d: &[u8], name: &[u8]) -> Found {
    if d.iter().zip(name).any(|(b, n)| b | 32 != *n) {
        return Found::No;
    }
    match d.get(name.len()) {
        None => Found::Incomplete,
        Some(b) if is_ws(*b) || matches!(b, b'\n' | b'>' | b'/') => Found::Yes,
        Some(_) => Found::No,
    }
}

/// Whether a tag, a declaration or an instruction starts with `d`, which follows a `<`.
fn starts_tag(d: &[u8]) -> bool {
    match d {
        [b'!', b, ..] => b.is_ascii_alphabetic(),
        [b, ..] => b.is_ascii_alphabetic() || matches!(b, b'/' | b'?'),
        [] => false,
    }
}

impl Cursor<'_> {
    pub(super) fn markup_quote_opens(&self, hit: usize) -> bool {
        self.st.markup.in_tag() && opens_value(self.before(hit))
    }

    /// Goes on at `i` after a part of a tag.
    fn markup_go(&mut self, markup: Markup, i: usize) -> Step {
        self.st.markup = markup;
        self.st.kind = Kind::Code;
        self.i = i;
        Step::Go
    }

    /// Follows a tag that starts or ends at `hit`. Passes when nothing does.
    pub(super) fn markup_step(&mut self, hit: usize, b: u8) -> Step {
        let partial = self.c.partial;
        let rest = &self.c.d[hit + 1..];
        let markup = self.st.markup;
        match (b, markup) {
            (b'<', Markup::Text) => {
                if partial && matches!(rest, [] | [b'!']) {
                    return self.stop_at(hit);
                }
                for (name, open) in [
                    (&b"style"[..], Markup::OpenStyle),
                    (b"script", Markup::OpenScript),
                ] {
                    match tag(rest, name) {
                        Found::Yes => return self.markup_go(open, hit + 1 + name.len()),
                        Found::Incomplete if partial => return self.stop_at(hit),
                        _ => {}
                    }
                }
                let next = if starts_tag(rest) {
                    Markup::Tag
                } else {
                    markup
                };
                self.markup_go(next, hit + 1)
            }
            (b'<', Markup::RawScript | Markup::RawStyle) => {
                let name: &[u8] = if markup == Markup::RawScript {
                    b"script"
                } else {
                    b"style"
                };
                let closed = match rest {
                    [] => Found::Incomplete,
                    [b'/', rest @ ..] => tag(rest, name),
                    _ => Found::No,
                };
                match closed {
                    Found::Yes => self.markup_go(Markup::Tag, hit + 2 + name.len()),
                    Found::Incomplete if partial => self.stop_at(hit),
                    _ => self.markup_go(markup, hit + 1),
                }
            }
            (b'>', m) if m.in_tag() => {
                let empty = self.before(hit) == b'/';
                let next = if empty { Markup::Text } else { m.after_tag() };
                self.markup_go(next, hit + 1)
            }
            _ => Step::Pass,
        }
    }

    #[inline(never)]
    pub(super) fn markup_code(&mut self) -> Step {
        while self.i < self.c.end() {
            let blocks = matches!(self.st.markup, Markup::Text | Markup::Tag);
            if blocks && self.i + WIDTH <= self.c.end() {
                if self.markup_blocks() == Step::Binary {
                    return Step::Binary;
                }
                if self.i >= self.c.end() {
                    break;
                }
            }
            let step = if self.st.markup.in_tag() {
                self.inside_tag()
            } else {
                self.outside_tag()
            };
            // An open comment or value needs the loop outside.
            if step != Step::Go || self.st.phase != Phase::Code {
                return step;
            }
        }
        Step::Stop
    }

    /// Text and tags, 64 bytes at once. Comments and values that end in their block are handled
    /// here. Stops where one of the others has to decide.
    fn markup_blocks(&mut self) -> Step {
        let d = self.c.d;
        let mut t = self.tallies();
        let mut i = self.i;
        let mut in_tag = self.st.markup == Markup::Tag;
        'blocks: while i + WIDTH <= d.len() {
            let b = U8x64::load(d, i);
            let tokens = any_of(b, [0, b'<', b'>', b'"', b'\''].map(U8x64::splat)).bitmask();
            let l = Lines::new(b, i);
            if tokens == 0 {
                t.span::<false>(&l, 0, WIDTH);
                i += WIDTH;
                continue;
            }
            if b.eq(0).any() {
                return Step::Binary;
            }
            let starts = b.eq(b'<').bitmask();
            let others = tokens & !starts;
            let mut at = 0;
            loop {
                let rest = since(if in_tag { others } else { starts }, at);
                if rest == 0 {
                    break;
                }
                let from = rest.trailing_zeros() as usize;
                t.span::<false>(&l, at, from);
                let hit = i + from;
                // What follows within the block.
                let after = &d[hit + 1..i + WIDTH];
                if !in_tag {
                    let close = match after {
                        [] => None,
                        [b'!', b'-', b'-', ..] => comment_end(d, b, i, from),
                        [b'!', ..] | [b's' | b'S'] | [b's' | b'S', _] => None,
                        [b's' | b'S', x, y, ..]
                            if matches!([x | 32, y | 32], [b'c', b'r'] | [b't', b'y']) =>
                        {
                            None
                        }
                        [x, ..] => {
                            in_tag = x.is_ascii_alphabetic() || matches!(x, b'/' | b'?');
                            t.mark_code();
                            at = from + 1;
                            continue;
                        }
                    };
                    let Some(close) = close else {
                        i = hit;
                        break 'blocks;
                    };
                    t.mark_comment();
                    t.span::<true>(&l, from + 4, close - 2);
                    t.mark_comment();
                    at = close + 1;
                    continue;
                }
                let q = d[hit];
                if q == b'>' {
                    in_tag = false;
                    t.mark_code();
                    at = from + 1;
                    continue;
                }
                // The start of the block can be behind that of the line or the chunk.
                if from == 0 {
                    i = hit;
                    break 'blocks;
                }
                if !opens_value(byte_before(d, hit, t.line_lo, t.prev)) {
                    t.mark_code();
                    at = from + 1;
                    continue;
                }
                let quotes = since(b.eq(q).bitmask(), from + 1);
                let ends = since(l.ends, from + 1);
                if quotes == 0 || ends.trailing_zeros() < quotes.trailing_zeros() {
                    i = hit;
                    break 'blocks;
                }
                t.mark_code();
                at = quotes.trailing_zeros() as usize + 1;
            }
            t.span::<false>(&l, at, WIDTH);
            i += WIDTH;
        }
        self.take_tallies(&t, i);
        self.seg_lo = i;
        self.st.markup = if in_tag { Markup::Tag } else { Markup::Text };
        Step::Go
    }

    /// Text and the inside of scripts, up to the next `<` or line end.
    fn outside_tag(&mut self) -> Step {
        let c = self.c;
        let d = c.d;
        let hit = find(d, self.i, [0, b'\n', b'<']);
        if hit > self.i {
            if self.st.kind != Kind::Code && has_text(&d[self.i..hit]) {
                self.st.kind = Kind::Code;
            } else if self.st.kind == Kind::Start {
                self.st.kind = Kind::Blank;
            }
        }
        match c.at(hit) {
            None => return self.stop_at(hit),
            Some(0) => return Step::Binary,
            Some(b'\n') => {
                self.newline(hit);
                return Step::Go;
            }
            Some(_) => {}
        }
        if self.st.markup == Markup::Text {
            let rest = &d[hit + 1..];
            if c.partial && b"!--".starts_with(rest) && rest.len() < 3 {
                return self.stop_at(hit);
            }
            if rest.starts_with(b"!--") {
                self.mark_comment();
                let from = hit + 4;
                let mut at = find(d, from, [0, b'\n', b'-']);
                while at + 2 < d.len() && d[at] == b'-' {
                    if d[at..].starts_with(b"-->") {
                        self.i = at + 3;
                        self.seg_lo = self.i;
                        return Step::Go;
                    }
                    at = find(d, at + 1, [0, b'\n', b'-']);
                }
                self.st.phase = Phase::Block { depth: 1 };
                self.i = from;
                return Step::Go;
            }
        }
        self.markup_step(hit, b'<')
    }

    /// The inside of a tag, up to its end.
    fn inside_tag(&mut self) -> Step {
        let d = self.c.d;
        while let Some(&b) = d.get(self.i) {
            let i = self.i;
            match b {
                0 => return Step::Binary,
                b'>' => return self.markup_step(i, b),
                b'"' | b'\'' => {
                    self.st.kind = Kind::Code;
                    self.i += 1;
                    if !opens_value(self.before(i)) {
                        continue;
                    }
                    let end = d[i + 1..].iter();
                    let end = end.take_while(|x| **x != b && !matches!(x, b'\n' | 0));
                    let end = i + 1 + end.count();
                    match d.get(end) {
                        Some(x) if *x == b => {
                            self.i = end + 1;
                            self.seg_lo = self.i;
                        }
                        Some(0) => return Step::Binary,
                        _ => {
                            let double = b == b'"';
                            let mode = if double { Str::Double } else { Str::Single };
                            self.st.phase = Phase::Str(mode);
                            self.i = end;
                            return Step::Go;
                        }
                    }
                }
                b'\n' => self.newline(i),
                _ => {
                    if self.st.kind != Kind::Code {
                        self.st.kind = if is_ws(b) {
                            self.st.kind.max(Kind::Blank)
                        } else {
                            Kind::Code
                        };
                    }
                    self.i += 1;
                }
            }
        }
        Step::Stop
    }
}

/// Where the `>` of the comment is that starts at `from` in the block `b` at `base`.
fn comment_end(d: &[u8], b: U8x64, base: usize, from: usize) -> Option<usize> {
    let mut ends = since(b.eq(b'>').bitmask(), from + 6);
    while ends != 0 {
        let end = ends.trailing_zeros() as usize;
        if d[base + end - 2..].starts_with(b"--") {
            return Some(end);
        }
        ends &= ends - 1;
    }
    None
}
