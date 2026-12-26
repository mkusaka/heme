//! Parsed structure for callers that do not want HTML or ANSI bytes: block batches with the
//! input range of every block, and inline events.
use crate::Flavor;
use crate::autolink::AutoKind;
use crate::blocks::{Block, Blocks, Column, Origins, Span, unescape_pipes};
use crate::inline::{Inline as Parser, Tag, Tok, code_span};
use crate::stream::EventStream;
use crate::url;

/// Receives each batch of finished top-level blocks.
pub trait Sink: FnMut(Batch<'_>, &mut Inlines<'_>) {}
impl<F: FnMut(Batch<'_>, &mut Inlines<'_>)> Sink for F {}

/// One drained batch. Spans of `events` index `text`; the cells of `columns` index the text of
/// their table.
pub struct Batch<'a> {
    pub events: &'a [Block],
    pub text: &'a [u8],
    pub columns: &'a [Column],
    /// Input range of each event with its markers, without a trailing line ending. A closing
    /// event has an empty range where its container ends.
    pub sources: &'a [Span],
    origin: Option<&'a Origins>,
}

impl<'a> Batch<'a> {
    pub(crate) fn new(b: &'a Blocks) -> Self {
        let origin = b.origin.as_deref();
        Batch {
            events: &b.events,
            text: &b.text,
            columns: &b.columns,
            sources: origin.map_or(&[], |o| &o.sources),
            origin,
        }
    }

    #[cfg(test)]
    pub fn run_count(&self) -> usize {
        self.origin.map_or(0, |o| o.run_count())
    }

    /// Input range that covers `span` of `text`. Spans out of range are clamped.
    pub fn source_span(&self, span: Span) -> Span {
        self.origin.map_or(0..0, |o| o.map(span))
    }
}

/// One inline event. Text is decoded; code has its padding stripped and line feeds folded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inline<'a> {
    Text(&'a [u8]),
    Code(&'a [u8]),
    Html(&'a [u8]),
    Autolink {
        kind: AutoKind,
        text: &'a [u8],
        safe: bool,
    },
    Open(Tag),
    Close(Tag),
    Link {
        dest: &'a [u8],
        title: Option<&'a [u8]>,
        safe: bool,
    },
    EndLink,
    Image {
        dest: &'a [u8],
        title: Option<&'a [u8]>,
        safe: bool,
    },
    EndImage,
    Break {
        hard: bool,
    },
}

/// Parses inline text with the flavor and the definitions of the document.
pub struct Inlines<'a> {
    pub(crate) inline: &'a mut Parser,
    pub(crate) code: &'a mut Vec<u8>,
    pub(crate) cell: &'a mut Vec<u8>,
}

impl Inlines<'_> {
    /// Calls `emit` for each inline event of `s`. Openers and closers are always balanced.
    pub fn parse(&mut self, s: &[u8], mut emit: impl FnMut(Inline<'_>)) {
        if s.is_empty() {
            return;
        }
        if !self.inline.parse(s) {
            return emit(Inline::Text(s));
        }
        let inl = &*self.inline;
        for tok in &inl.toks {
            let auto = |kind, text| {
                let prefixed = matches!(kind, AutoKind::Email | AutoKind::Www);
                Inline::Autolink {
                    kind,
                    text,
                    safe: prefixed || url::is_safe(text),
                }
            };
            match *tok {
                Tok::Text(a, b) if a == b => {}
                Tok::Text(a, b) => emit(Inline::Text(&s[a..b])),
                Tok::TextPool(a, b) => emit(Inline::Text(&inl.pool[a..b])),
                Tok::Code(a, b) => {
                    let mut text = code_span(&s[a..b]);
                    if text.contains(&b'\n') {
                        self.code.clear();
                        let fold = |b: &u8| if *b == b'\n' { b' ' } else { *b };
                        self.code.extend(text.iter().map(fold));
                        text = self.code;
                    }
                    emit(Inline::Code(text));
                }
                Tok::Html(a, b) => emit(Inline::Html(&s[a..b])),
                Tok::AutoUri(a, b) => emit(auto(AutoKind::Uri, &s[a..b])),
                Tok::AutoUriPool(a, b) => emit(auto(AutoKind::Uri, &inl.pool[a..b])),
                Tok::AutoEmail(a, b) => emit(auto(AutoKind::Email, &s[a..b])),
                Tok::AutoAddress(a, b) => emit(auto(AutoKind::Address, &s[a..b])),
                Tok::AutoWww(a, b) => emit(auto(AutoKind::Www, &s[a..b])),
                Tok::Open(slot) => {
                    let link = &inl.links[slot];
                    let dest = inl.dest(s, &link.target);
                    let bytes = inl.target_bytes(s, link.target.origin);
                    let title = link.target.title.clone().map(|t| &bytes[t]);
                    let safe = link.target.safe;
                    emit(if link.image {
                        Inline::Image { dest, title, safe }
                    } else {
                        Inline::Link { dest, title, safe }
                    });
                }
                Tok::Close(slot) if inl.links[slot].image => emit(Inline::EndImage),
                Tok::Close(_) => emit(Inline::EndLink),
                Tok::Break { hard } => emit(Inline::Break { hard }),
                Tok::Delim(slot) => {
                    let d = &inl.delims[slot];
                    for tag in inl.closes(d) {
                        emit(Inline::Close(tag));
                    }
                    if d.literal > 0 {
                        self.code.clear();
                        self.code.resize(d.literal, d.ch);
                        emit(Inline::Text(self.code));
                    }
                    for tag in inl.opens(d) {
                        emit(Inline::Open(tag));
                    }
                }
            }
        }
    }

    /// `parse` for a table cell, which drops the backslash of `\|` first, even in code spans.
    pub fn parse_cell(&mut self, cell: &[u8], emit: impl FnMut(Inline<'_>)) {
        if !cell.contains(&b'\\') {
            return self.parse(cell, emit);
        }
        let mut text = std::mem::take(self.cell);
        text.clear();
        unescape_pipes(cell, &mut text);
        self.parse(&text, emit);
        *self.cell = text;
    }
}

/// Parses a whole document.
pub fn parse_events(s: &str, flavor: Flavor, mut sink: impl Sink) {
    let mut stream = EventStream::new(flavor);
    stream.feed(s.as_bytes(), &mut sink);
    stream.finish(&mut sink);
}
