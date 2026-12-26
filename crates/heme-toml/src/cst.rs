//! A lossless view of a valid document: every key, value, comment and blank line as byte spans of
//! the original text, line endings included.
use crate::lex::key;
use crate::simd::{self, Stops};
use crate::text::{Spec, newline, skip_ws, stop};
use heme_simd::{M8, Raw, U8};
use std::borrow::Cow;
use std::ops::Range;

pub type Span = Range<usize>;

#[derive(Debug)]
pub struct Key<'a> {
    pub span: Span,
    pub name: Cow<'a, str>,
}

/// One step of a section's address. `index` is set for an element of an array of tables.
#[derive(Clone, PartialEq, Debug)]
pub struct Part<'a> {
    pub key: Cow<'a, str>,
    pub index: Option<usize>,
}

/// A line of its own inside an array or inline table.
#[derive(Debug)]
pub enum Trivia {
    Blank,
    Comment(Span),
}

/// An array element, or an inline table entry when it has keys.
#[derive(Debug)]
pub struct Item<'a> {
    pub leading: Vec<Trivia>,
    pub keys: Vec<Key<'a>>,
    /// From the first key, or the value when there is none.
    pub start: usize,
    pub value: Value<'a>,
    /// A comment after the value whose comma follows on a later line.
    pub comment_before_comma: Option<Span>,
    pub before_comma: Vec<Trivia>,
    pub comma: Option<Span>,
    pub comment: Option<Span>,
}

#[derive(Debug)]
pub struct Container<'a> {
    pub multiline: bool,
    pub items: Vec<Item<'a>>,
    pub trailing: Vec<Trivia>,
}

#[derive(Debug)]
pub enum Shape<'a> {
    Scalar,
    Array(Container<'a>),
    Inline(Container<'a>),
}

#[derive(Debug)]
pub struct Value<'a> {
    pub span: Span,
    pub shape: Shape<'a>,
}

#[derive(Debug)]
pub struct Entry<'a> {
    /// The whole line or lines, with the line ending.
    pub line: Span,
    pub indent: Span,
    pub keys: Vec<Key<'a>>,
    pub value: Value<'a>,
    pub comment: Option<Span>,
    /// Whether a line ending follows.
    pub ended: bool,
}

#[derive(Debug)]
pub enum Line<'a> {
    Blank,
    Comment { line: Span, text: Span },
    Entry(Entry<'a>),
}

/// The part before the first header, or a header with what follows it.
#[derive(Debug, Default)]
pub struct Section<'a> {
    /// `[[...]]` rather than `[...]`.
    pub array: bool,
    pub leading: Vec<Span>,
    pub header_end: usize,
    pub keys: Vec<Key<'a>>,
    pub comment: Option<Span>,
    /// Whether a line ending follows the header.
    pub ended: bool,
    pub lines: Vec<Line<'a>>,
    /// From the first leading comment to the start of the next section.
    pub span: Span,
    pub addr: Vec<Part<'a>>,
}

#[derive(Debug)]
pub struct Doc<'a> {
    /// The line ending of the first line, used for new lines.
    pub eol: &'static str,
    pub sections: Vec<Section<'a>>,
    /// The address of every array of tables, its last part without index, and its length.
    pub arrays: Vec<(Vec<Part<'a>>, usize)>,
}

struct Scanner<'a> {
    src: &'a str,
    at: usize,
    spec: Spec,
}

impl<'a> Scanner<'a> {
    fn s(&self) -> &'a [u8] {
        self.src.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.s().get(self.at).copied()
    }

    fn ws(&mut self) {
        self.at = skip_ws(self.s(), self.at);
    }

    fn eat(&mut self, c: u8) -> Option<Span> {
        (self.peek() == Some(c)).then(|| {
            self.at += 1;
            self.at - 1..self.at
        })
    }

    fn newline(&mut self) -> bool {
        let n = newline(self.s(), self.at);
        self.at += n;
        n > 0
    }

    fn comment(&mut self) -> Option<Span> {
        if self.peek() != Some(b'#') {
            return None;
        }
        let start = self.at;
        let nl = memchr::memchr(b'\n', &self.s()[start..]);
        self.at = nl.map_or(self.src.len(), |n| start + n);
        // The document is valid, so a CR can only be part of the line ending.
        if nl.is_some() && self.s()[self.at - 1] == b'\r' {
            self.at -= 1;
        }
        Some(start..self.at)
    }

    /// `a.b` with the spaces around it.
    fn keys(&mut self) -> Vec<Key<'a>> {
        let mut keys = Vec::with_capacity(1);
        loop {
            self.ws();
            let start = self.at;
            let (name, end) = key(self.src, start, self.spec).expect("the document is valid");
            self.at = end;
            let span = start..end;
            keys.push(Key { span, name });
            self.ws();
            if self.eat(b'.').is_none() {
                return keys;
            }
        }
    }

    fn assigned(&mut self) -> Vec<Key<'a>> {
        let keys = self.keys();
        self.eat(b'=');
        self.ws();
        keys
    }

    fn value(&mut self) -> Value<'a> {
        let start = self.at;
        let shape = match self.peek() {
            Some(b'[') => Shape::Array(self.container(b']')),
            Some(b'{') => Shape::Inline(self.container(b'}')),
            Some(b'"' | b'\'') => {
                self.at = quoted_end(self.s(), start);
                Shape::Scalar
            }
            _ => {
                self.at = bare_scalar_end(self.s(), start);
                Shape::Scalar
            }
        };
        let span = start..self.at;
        Value { span, shape }
    }

    /// Comments and blank lines. `fresh` says whether `at` is the start of a line.
    fn trivia(&mut self, mut fresh: bool, multiline: &mut bool) -> Vec<Trivia> {
        let mut out = Vec::new();
        loop {
            self.ws();
            if let Some(c) = self.comment() {
                out.push(Trivia::Comment(c));
                if self.newline() {
                    *multiline = true;
                    fresh = true;
                }
            } else if self.newline() {
                *multiline = true;
                if fresh {
                    out.push(Trivia::Blank);
                }
                fresh = true;
            } else {
                return out;
            }
        }
    }

    fn container(&mut self, close: u8) -> Container<'a> {
        self.at += 1;
        let mut multiline = false;
        let mut items = Vec::new();
        let mut fresh = false;
        loop {
            let leading = self.trivia(fresh, &mut multiline);
            if self.eat(close).is_some() {
                return Container {
                    multiline,
                    items,
                    trailing: leading,
                };
            }
            let start = self.at;
            let keys = if close == b'}' {
                self.assigned()
            } else {
                Vec::new()
            };
            let value = self.value();
            self.ws();
            let mut item = Item {
                leading,
                keys,
                start,
                value,
                comment_before_comma: None,
                before_comma: Vec::new(),
                comma: None,
                comment: None,
            };
            if self.eat(close).is_some() {
                items.push(item);
                return Container {
                    multiline,
                    items,
                    trailing: Vec::new(),
                };
            }
            if self.peek() != Some(b',') {
                let same_line = self.comment();
                fresh = self.newline();
                multiline |= fresh;
                let between = self.trivia(fresh, &mut multiline);
                if self.eat(close).is_some() {
                    item.comment = same_line;
                    items.push(item);
                    return Container {
                        multiline,
                        items,
                        trailing: between,
                    };
                }
                item.comment_before_comma = same_line;
                item.before_comma = between;
            }
            item.comma = self.eat(b',');
            self.ws();
            item.comment = self.comment();
            fresh = self.newline();
            multiline |= fresh;
            items.push(item);
        }
    }

    fn header(&mut self, start: usize) -> Section<'a> {
        self.at += 1;
        let array = self.eat(b'[').is_some();
        let keys = self.keys();
        self.at += 1 + usize::from(array);
        self.ws();
        let comment = self.comment();
        let ended = self.newline();
        Section {
            array,
            header_end: self.at,
            keys,
            comment,
            ended,
            span: start..self.src.len(),
            ..Section::default()
        }
    }
}

/// The end of the valid string that starts at `at`.
pub fn quoted_end(s: &[u8], at: usize) -> usize {
    let quote = s[at];
    let other = if quote == b'"' { b'\\' } else { quote };
    let multiline = s[at..].starts_with(&[quote; 3]);
    let mut i = at + if multiline { 3 } else { 1 };
    loop {
        i = stop(s, i, quote, other);
        if s[i] == b'\\' && quote == b'"' {
            i += 2;
        } else if s[i] != quote {
            i += 1;
        } else if !multiline {
            return i + 1;
        } else {
            let run = s[i..].iter().take(5).take_while(|c| **c == quote).count();
            i += run;
            if run >= 3 {
                return i;
            }
        }
    }
}

/// What ends a value without quotes.
struct ScalarEnd;

impl Stops for ScalarEnd {
    #[inline(always)]
    fn lanes<R: Raw>(&self, v: U8<R>) -> M8<R> {
        v.eq(b',') | v.eq(b']') | v.eq(b'}') | v.eq(b'#') | v.eq(b'\n') | v.eq(b'\r')
    }
    #[inline(always)]
    fn one(&self, b: u8) -> bool {
        matches!(b, b',' | b']' | b'}' | b'#' | b'\n' | b'\r')
    }
}

#[inline]
pub fn bare_scalar_end(s: &[u8], at: usize) -> usize {
    let mut end = simd::find(s, at, ScalarEnd);
    while matches!(s[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    end
}

/// Splits `src`, which must be a valid document.
pub fn parse(src: &str, spec: Spec) -> Doc<'_> {
    let mut p = Scanner { src, at: 0, spec };
    let mut sections = vec![Section {
        span: 0..src.len(),
        ..Section::default()
    }];
    while p.at < src.len() {
        let start = p.at;
        p.ws();
        let indent = start..p.at;
        let last = sections.len() - 1;
        let lines = &mut sections[last].lines;
        if p.newline() || p.at == src.len() {
            lines.push(Line::Blank);
        } else if let Some(text) = p.comment() {
            p.newline();
            let line = start..p.at;
            lines.push(Line::Comment { line, text });
        } else if p.peek() == Some(b'[') {
            // Comments right above a header belong to it.
            let mut start = start;
            let mut leading = Vec::new();
            while let Some(Line::Comment { line, text }) = lines.last() {
                start = line.start;
                leading.push(text.clone());
                lines.pop();
            }
            leading.reverse();
            sections[last].span.end = start;
            let header = p.header(start);
            sections.push(Section { leading, ..header });
        } else {
            let keys = p.assigned();
            let value = p.value();
            p.ws();
            let comment = p.comment();
            let ended = p.newline();
            lines.push(Line::Entry(Entry {
                line: start..p.at,
                indent,
                keys,
                value,
                comment,
                ended,
            }));
        }
    }
    let first = memchr::memchr(b'\n', src.as_bytes());
    let crlf = first.is_some_and(|n| n > 0 && src.as_bytes()[n - 1] == b'\r');
    let arrays = address(&mut sections);
    let eol = if crlf { "\r\n" } else { "\n" };
    Doc {
        eol,
        sections,
        arrays,
    }
}

/// Fills in the address of every section and returns the arrays of tables.
fn address<'a>(sections: &mut [Section<'a>]) -> Vec<(Vec<Part<'a>>, usize)> {
    let mut arrays: Vec<(Vec<Part>, usize)> = Vec::new();
    let mut numbers = std::collections::HashMap::<String, usize>::new();
    for section in &mut sections[1..] {
        let mut addr: Vec<Part> = Vec::with_capacity(section.keys.len());
        // An unambiguous spelling of `addr`, to find arrays by.
        let mut id = String::new();
        for (i, key) in section.keys.iter().enumerate() {
            use std::fmt::Write;
            write!(id, "{}:{}", key.name.len(), key.name).unwrap();
            let known = numbers.get(&id).copied();
            let index = if i + 1 < section.keys.len() {
                known.map(|n| arrays[n].1 - 1)
            } else if !section.array {
                None
            } else if let Some(n) = known {
                arrays[n].1 += 1;
                Some(arrays[n].1 - 1)
            } else {
                let mut path = addr.clone();
                path.push(Part {
                    key: key.name.clone(),
                    index: None,
                });
                numbers.insert(id.clone(), arrays.len());
                arrays.push((path, 1));
                Some(0)
            };
            if let Some(n) = index {
                write!(id, "[{n}]").unwrap();
            }
            addr.push(Part {
                key: key.name.clone(),
                index,
            });
        }
        section.addr = addr;
    }
    arrays
}
