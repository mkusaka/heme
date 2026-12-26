//! Block structure: container matching, leaf blocks and pipe tables. Works on one line at a time
//! and appends events whose spans index the normalized `text`.
use crate::Flavor;
use crate::bytes::*;
use crate::inline::TickScan;
use crate::raw::{self, RawBlock};
use crate::reference::RefBook;
use crate::simd::{V16, load32, tz};
use std::ops::Range;

pub type Span = Range<usize>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    None,
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    None,
    Unchecked,
    Checked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    Bullet,
    /// For later items, the ordinal of that item.
    Ordered(u64),
}

/// Tightness belongs to the first item of a list; its paragraphs look it up at render time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Position {
    First { tight: bool },
    Next,
}

/// `cell` indexes the table's own text.
#[derive(Clone, Debug)]
pub struct Column {
    pub cell: Span,
    pub align: Align,
}

#[derive(Clone, Debug)]
pub enum Block {
    /// A run of nested quote markers opens as one event.
    Quote(usize),
    EndQuote(usize),
    Item {
        kind: List,
        position: Position,
        task: Task,
    },
    EndItem,
    /// Closes the last item together with `count` nested lists of the same kind.
    EndList {
        kind: List,
        count: usize,
    },
    Heading {
        level: u8,
        text: Span,
    },
    /// `parent` is the first item of the enclosing list.
    Para {
        text: Span,
        parent: Option<usize>,
    },
    Rule,
    Code {
        info: Span,
        text: Span,
    },
    Raw(Span),
    /// `columns` indexes `Blocks::columns`; `body` is the offset of the first body row in `text`.
    Table {
        text: Span,
        columns: Span,
        body: usize,
    },
}

pub fn is_tight_para(events: &[Block], at: usize) -> bool {
    if let Some(Block::Para {
        parent: Some(list), ..
    }) = events.get(at)
    {
        return matches!(
            events.get(*list),
            Some(Block::Item {
                position: Position::First { tight: true },
                ..
            })
        );
    }
    false
}

#[derive(Clone, Copy)]
enum Frame {
    Quote {
        /// Depth just above the enclosing quote frame.
        previous: usize,
        count: usize,
    },
    Item {
        list: usize,
        item: usize,
        pad: usize,
        delim: u8,
    },
}

#[derive(Clone)]
enum Leaf {
    Idle,
    /// `last` is where the paragraph's last line starts.
    Para {
        last: usize,
    },
    Indented {
        end: usize,
    },
    Fence {
        ch: u8,
        count: usize,
        indent: usize,
        info: Span,
    },
    Raw(RawBlock),
    Table {
        columns: Span,
        body: usize,
    },
}

/// A tab may straddle the edge of a marker: `spare` columns of it belong to what follows.
#[derive(Clone, Copy, Default)]
pub struct Pos {
    pub at: usize,
    pub col: usize,
    pub spare: usize,
}

#[inline(always)]
fn indent(s: &[u8], pos: Pos, limit: usize) -> Pos {
    if pos.spare == 0 && !s.get(pos.at).is_some_and(|b| is_blank(*b)) {
        return pos;
    }
    let mut c = pos;
    let take = c.spare.min(limit);
    c.spare -= take;
    c.col += take;
    while c.col - pos.col < limit {
        match s.get(c.at) {
            Some(b' ') => {
                c.at += 1;
                c.col += 1;
                c.spare = 0;
            }
            Some(b'\t') => {
                let width = 4 - (c.col & 3);
                let n = width.min(limit - (c.col - pos.col));
                c.at += 1;
                c.col += n;
                c.spare = width - n;
            }
            _ => break,
        }
    }
    c
}

/// `indent` without a limit.
#[inline(always)]
fn skip_indent(s: &[u8], pos: Pos) -> Pos {
    let mut c = Pos {
        at: pos.at,
        col: pos.col + pos.spare,
        spare: 0,
    };
    loop {
        match s.get(c.at) {
            Some(b' ') => c.col += 1,
            Some(b'\t') => c.col += 4 - (c.col & 3),
            _ => return c,
        }
        c.at += 1;
    }
}

fn past_marker(s: &[u8], mark: Pos, size: usize) -> Pos {
    let c = Pos {
        at: mark.at + size,
        col: mark.col + size,
        spare: 0,
    };
    indent(s, c, 1)
}

#[derive(Clone, Copy)]
struct Marker {
    kind: List,
    delim: u8,
    width: usize,
}

fn marker_at(s: &[u8], at: usize) -> Option<Marker> {
    let ends = |i: usize| s.get(i).is_none_or(|b| is_blank(*b));
    let b = s[at];
    if matches!(b, b'-' | b'*' | b'+') {
        return ends(at + 1).then_some(Marker {
            kind: List::Bullet,
            delim: b,
            width: 1,
        });
    }
    let n = s[at..].iter().take_while(|b| b.is_ascii_digit()).count();
    let delim = *s.get(at + n)?;
    if n == 0 || n > 9 || (delim != b'.' && delim != b')') || !ends(at + n + 1) {
        return None;
    }
    let start = s[at..at + n]
        .iter()
        .fold(0, |v, b| v * 10 + u64::from(b - b'0'));
    Some(Marker {
        kind: List::Ordered(start),
        delim,
        width: n + 1,
    })
}

/// A failed thematic break also rules out every later start on the same run, which keeps
/// `- - - ... text` linear.
fn thematic(s: &[u8], at: usize, ruled_out: &mut usize) -> bool {
    if at < *ruled_out {
        return false;
    }
    let mut count = 0;
    for (i, b) in s.iter().enumerate().skip(at) {
        if *b == s[at] {
            count += 1;
        } else if !is_blank(*b) {
            *ruled_out = i;
            return false;
        }
    }
    count >= 3
}

#[derive(Clone, Copy)]
struct Fence {
    ch: u8,
    run: usize,
    info: usize,
}

fn fence_open(s: &[u8], at: usize) -> Option<Fence> {
    let ch = s[at];
    let run = run_len(s, at, ch);
    if run < 3 || (ch == b'`' && memchr::memchr(b'`', &s[at + run..]).is_some()) {
        return None;
    }
    Some(Fence {
        ch,
        run,
        info: at + run,
    })
}

/// (level, start, end) of an ATX heading's text.
pub fn atx_open(s: &[u8], at: usize) -> Option<(u8, usize, usize)> {
    let level = run_len(s, at, b'#');
    let after = at + level;
    if level > 6 || s.get(after).is_some_and(|b| !is_blank(*b)) {
        return None;
    }
    let (st, mut en) = trim_blanks(s, after, s.len());
    let mut k = en;
    while k > st && s[k - 1] == b'#' {
        k -= 1;
    }
    if k == st || is_blank(s[k - 1]) {
        en = trim_blanks(s, st, k).1;
    }
    Some((level as u8, st, en))
}

#[derive(Clone, Copy)]
enum Opening {
    Text,
    Indented,
    Quote,
    List(Marker),
    Fence(Fence),
    Heading(u8, usize, usize),
    Raw(RawBlock),
    Rule,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Block,
    /// The next line of an open paragraph.
    Continuation,
    /// A paragraph line that lacks some container markers.
    Lazy,
}

fn opening(s: &[u8], pos: Pos, first: Pos, context: Context, ruled_out: &mut usize) -> Opening {
    if first.col - pos.col >= 4 {
        return if context == Context::Block {
            Opening::Indented
        } else {
            Opening::Text
        };
    }
    let at = first.at;
    match s[at] {
        b'>' => return Opening::Quote,
        b'#' => {
            if let Some((level, st, en)) = atx_open(s, at) {
                return Opening::Heading(level, st, en);
            }
        }
        b'`' | b'~' => {
            if let Some(f) = fence_open(s, at) {
                return Opening::Fence(f);
            }
        }
        b'<' => {
            if let Some(kind) = raw::block_start(&s[at..], context != Context::Block) {
                return Opening::Raw(kind);
            }
        }
        b @ (b'*' | b'-' | b'_' | b'+' | b'0'..=b'9') => {
            if matches!(b, b'*' | b'-' | b'_') && thematic(s, at, ruled_out) {
                return Opening::Rule;
            }
            if let Some(m) = marker_at(s, at) {
                if context == Context::Continuation
                    && (matches!(m.kind, List::Ordered(n) if n != 1)
                        || all_blank(&s[at + m.width..]))
                {
                    return Opening::Text;
                }
                return Opening::List(m);
            }
        }
        _ => {}
    }
    Opening::Text
}

/// Bytes that can start an indent, a container, another block, an underline or a delimiter row.
static BLOCK_START: [bool; 256] = {
    let set = b"\t #*+-0123456789:<=>_`|~";
    let mut t = [false; 256];
    let mut i = 0;
    while i < set.len() {
        t[set[i] as usize] = true;
        i += 1;
    }
    t
};

/// Whether a line starting with `b` can only be paragraph text.
#[inline(always)]
pub fn plain_line_start(b: u8) -> bool {
    !BLOCK_START[usize::from(b)]
}

/// What the caller keeps of the blocks it feeds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// Each finished top-level block is drained at once.
    Nothing,
    /// Events pile up until the end of the input.
    All,
    /// Only reference definitions matter; code and table rows cannot hold any.
    Definitions,
}

/// Outcome of `Blocks::quick_line`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Quick {
    /// The full scan has to run.
    No,
    Done,
    /// The line closed a top-level block, which can be drained.
    Closed,
}

/// Returned when a line opens a new top-level block while finished events are still queued, so
/// that they can be emitted first.
pub struct Root {
    first: Pos,
    open: Opening,
    ruled_out: usize,
}

/// Maps a piece of `Blocks::text`, from the end of the run before it, to input bytes. Runs of
/// equal length map byte for byte; others are one token, such as CRLF read as a line feed or the
/// rest of a split tab.
#[derive(Clone, Debug)]
struct Run {
    end: usize,
    src: Span,
}

/// Where the queued events and their text come from in the input.
#[derive(Clone, Default, Debug)]
pub struct Origins {
    /// Parallel to `Blocks::events`.
    pub sources: Vec<Span>,
    runs: Vec<Run>,
    /// Opening event of each frame in the path.
    open_events: Vec<usize>,
    /// The current line without its terminator, and the start of the line after it.
    pub line: Span,
    pub line_next: usize,
    leaf: Span,
    last_content_end: usize,
}

impl Origins {
    fn clear(&mut self) {
        self.sources.clear();
        self.runs.clear();
        self.open_events.clear();
        self.last_content_end = 0;
    }

    /// Input offset of a column, which may start inside a tab.
    fn column(&self, pos: Pos) -> usize {
        self.line.start + pos.at - usize::from(pos.spare > 0)
    }

    fn record(&mut self, text: Span, src: Span) {
        if text.is_empty() {
            return;
        }
        if text.len() == src.len()
            && let Some((last, before)) = self.runs.split_last_mut()
        {
            let start = before.last().map_or(0, |r| r.end);
            let linear = last.end - start == last.src.len();
            if linear && last.end == text.start && last.src.end == src.start {
                last.end = text.end;
                last.src.end = src.end;
                return;
            }
        }
        self.runs.push(Run { end: text.end, src });
    }

    #[cfg(test)]
    pub fn run_count(&self) -> usize {
        self.runs.len()
    }

    /// Input range that covers `span` of the text. Out-of-range ends are clamped.
    pub fn map(&self, span: Span) -> Span {
        let fallback = self.sources.first().map_or(0, |s| s.start);
        map_span(&self.runs, span, fallback)
    }
}

fn map_span(runs: &[Run], span: Span, fallback: usize) -> Span {
    let Some(last) = runs.last() else {
        return fallback..fallback;
    };
    // Input range of the text byte at `at`.
    let byte = |at: usize| {
        let i = runs.partition_point(|r| r.end <= at).min(runs.len() - 1);
        let start = if i == 0 { 0 } else { runs[i - 1].end };
        let Run { end, src } = &runs[i];
        if end - start == src.len() {
            let k = src.start + at - start;
            k..k + 1
        } else {
            src.clone()
        }
    };
    let start = span.start.min(last.end);
    let end = span.end.min(last.end).max(start);
    if start < end {
        return byte(start).start..byte(end - 1).end;
    }
    let at = if start == last.end {
        last.src.end
    } else {
        byte(start).start
    };
    at..at
}

#[derive(Clone)]
pub struct Blocks {
    path: Vec<Frame>,
    pub events: Vec<Block>,
    pub columns: Vec<Column>,
    pub text: Vec<u8>,
    leaf: Leaf,
    start: usize,
    quote_depth: usize,
    /// Scratch rows for table detection.
    heads: Vec<Span>,
    rules: Vec<Span>,
    /// A blank line was seen since the last content of the innermost list.
    separated: bool,
    /// No line was read yet, so a byte order mark may follow.
    pub first_line: bool,
    flavor: Flavor,
    /// Raw input offsets, kept only for event streams.
    pub origin: Option<Box<Origins>>,
}

impl Blocks {
    pub fn new(flavor: Flavor) -> Self {
        Blocks {
            path: vec![],
            events: vec![],
            columns: vec![],
            text: vec![],
            leaf: Leaf::Idle,
            start: 0,
            quote_depth: 0,
            heads: vec![],
            rules: vec![],
            separated: false,
            first_line: true,
            flavor,
            origin: None,
        }
    }

    /// Back to the start of a document, keeping buffers.
    pub fn reset(&mut self, flavor: Flavor) {
        self.path.clear();
        self.clear_events();
        self.leaf = Leaf::Idle;
        self.start = 0;
        self.quote_depth = 0;
        self.separated = false;
        self.first_line = true;
        self.flavor = flavor;
        if let Some(o) = &mut self.origin {
            o.line = 0..0;
            o.line_next = 0;
            o.leaf = 0..0;
        }
    }

    /// Whether every block is closed.
    #[inline(always)]
    pub fn at_root(&self) -> bool {
        self.path.is_empty() && matches!(self.leaf, Leaf::Idle)
    }

    /// Whether no container is open.
    #[inline(always)]
    pub fn at_top(&self) -> bool {
        self.path.is_empty()
    }

    /// Whether the next line starts a top-level block and nothing is queued before it.
    #[inline(always)]
    pub fn is_fresh(&self) -> bool {
        self.at_root() && self.events.is_empty()
    }

    /// The fence character if a top-level fence without a margin is open.
    #[inline(always)]
    pub fn flat_fence(&self) -> Option<u8> {
        match self.leaf {
            Leaf::Fence { ch, indent: 0, .. } if self.path.is_empty() => Some(ch),
            _ => None,
        }
    }

    /// Makes room for the rest of a chunk once events are held to the end of the input.
    pub fn reserve_tail(&mut self, bytes: usize) {
        self.text.reserve(bytes);
        if bytes >= 256 {
            self.events.reserve(bytes >> 7);
        }
    }

    pub fn clear_events(&mut self) {
        if let Some(o) = &mut self.origin {
            o.clear();
        }
        self.events.clear();
        self.columns.clear();
        self.text.clear();
    }

    /// Bytes kept alive by queued events, for the caller's replay threshold.
    pub fn held_bytes(&self) -> usize {
        self.text.len()
            + self.events.len() * size_of::<Block>()
            + self.columns.len() * size_of::<Column>()
            + self.path.len() * size_of::<Frame>()
            + self.origin.as_ref().map_or(0, |o| {
                o.sources.len() * size_of::<Span>()
                    + o.runs.len() * size_of::<Run>()
                    + o.open_events.len() * size_of::<usize>()
            })
    }

    /// Opens a top-level paragraph from whole lines (each with its line feed).
    pub fn open_para(&mut self, lines: &[u8], last: usize) {
        self.start = self.text.len();
        self.text.extend_from_slice(lines);
        self.leaf = Leaf::Para {
            last: self.start + last,
        };
        self.separated = false;
    }

    pub fn note_blank(&mut self) {
        self.separated = false;
    }

    /// Consumes a line that needs no container matching.
    #[inline]
    pub fn quick_line(&mut self, s: &[u8], hold: Hold, refs: &mut RefBook) -> Quick {
        if !self.path.is_empty() {
            return Quick::No;
        }
        match self.leaf {
            Leaf::Idle => {
                if self.first_line || !(self.events.is_empty() || hold == Hold::All) {
                    return Quick::No;
                }
                let Some(b) = s.first() else {
                    self.separated = false;
                    return Quick::Done;
                };
                if plain_line_start(*b) {
                    self.start = self.text.len();
                    self.push_full_line(s);
                    self.note_content();
                    self.leaf = Leaf::Para { last: self.start };
                    self.separated = false;
                    return Quick::Done;
                }
                // The remaining cases do not track input offsets.
                if self.origin.is_some() {
                    return Quick::No;
                }
                if matches!(b, b'`' | b'~')
                    && let Some(f) = fence_open(s, 0)
                {
                    let info = self.store(&s[f.info..], f.info);
                    self.start = self.text.len();
                    self.leaf = Leaf::Fence {
                        ch: f.ch,
                        count: f.run,
                        indent: 0,
                        info,
                    };
                    self.separated = false;
                    return Quick::Done;
                }
                if hold == Hold::All
                    && *b == b'#'
                    && let Some((level, st, en)) = atx_open(s, 0)
                {
                    let text = self.store(&s[st..en], st);
                    self.events.push(Block::Heading { level, text });
                    self.separated = false;
                    return Quick::Done;
                }
                Quick::No
            }
            Leaf::Para { .. } => match s.first() {
                Some(b) if plain_line_start(*b) => {
                    self.leaf = Leaf::Para {
                        last: self.text.len(),
                    };
                    self.push_full_line(s);
                    self.note_content();
                    Quick::Done
                }
                None if hold == Hold::All && self.origin.is_none() => {
                    self.finish_para(self.text.len(), 0, refs);
                    self.separated = false;
                    Quick::Done
                }
                _ => Quick::No,
            },
            Leaf::Fence {
                ch,
                count,
                indent: 0,
                ref info,
            } => {
                let mut k = 0;
                while k < 3 && s.get(k) == Some(&b' ') {
                    k += 1;
                }
                if s.get(k) != Some(&ch) {
                    if hold != Hold::Definitions {
                        self.push_full_line(s);
                        self.note_leaf_content();
                    }
                    return Quick::Done;
                }
                if self.origin.is_some() {
                    return Quick::No;
                }
                let n = run_len(s, k, ch);
                if n >= count && all_blank(&s[k + n..]) {
                    self.events.push(Block::Code {
                        info: info.clone(),
                        text: self.start..self.text.len(),
                    });
                    self.leaf = Leaf::Idle;
                    return Quick::Closed;
                }
                Quick::No
            }
            // A leading pipe continues a table in both table flavors.
            Leaf::Table { .. } if s.first() == Some(&b'|') => {
                if hold != Hold::Definitions {
                    self.push_full_line(s);
                    self.note_leaf_content();
                }
                Quick::Done
            }
            _ => Quick::No,
        }
    }

    /// Appends whole lines to an open fence.
    pub fn push_code(&mut self, lines: &[u8]) {
        self.text.extend_from_slice(lines);
    }

    #[inline(always)]
    fn push_full_line(&mut self, s: &[u8]) {
        if self.origin.is_some() {
            return self.push_tracked(s, Pos::default(), 0);
        }
        self.text.reserve(s.len() + 1);
        self.text.extend_from_slice(s);
        self.text.push(b'\n');
    }

    #[inline(always)]
    fn push_line(&mut self, s: &[u8], pos: Pos) {
        if self.origin.is_some() {
            return self.push_tracked(s, pos, 0);
        }
        if pos.spare > 0 {
            self.text.resize(self.text.len() + pos.spare, b' ');
        }
        self.push_full_line(&s[pos.at.min(s.len())..]);
    }

    /// `push_line` that also records where the bytes came from. `s` starts `off` bytes into the
    /// input line.
    #[cold]
    fn push_tracked(&mut self, s: &[u8], pos: Pos, off: usize) {
        let Some(o) = &mut self.origin else { return };
        let mut at = self.text.len();
        if pos.spare > 0 {
            self.text.resize(at + pos.spare, b' ');
            let tab = o.line.start + off + pos.at - 1;
            o.record(at..at + pos.spare, tab..tab + 1);
            at += pos.spare;
        }
        let part = &s[pos.at.min(s.len())..];
        self.text.extend_from_slice(part);
        self.text.push(b'\n');
        let end = at + part.len();
        let src = o.line.start + off + pos.at;
        let next = o.line_next;
        if part.is_empty() {
            o.record(at..at + 1, o.line.end..next);
        } else if src + part.len() == o.line.end && next == o.line.end + 1 {
            o.record(at..end + 1, src..next);
        } else {
            o.record(at..end, src..src + part.len());
            o.record(end..end + 1, o.line.end..next);
        }
    }

    /// Appends `s`, which starts `off` bytes into the input line.
    fn store(&mut self, s: &[u8], off: usize) -> Span {
        let start = self.text.len();
        self.text.extend_from_slice(s);
        let span = start..self.text.len();
        if let Some(o) = &mut self.origin {
            let src = o.line.start + off;
            o.record(span.clone(), src..src + s.len());
        }
        span
    }

    /// Queues an event with the input range it covers.
    #[inline(always)]
    fn push_event(&mut self, event: Block, source: impl FnOnce(&Origins) -> Span) {
        self.events.push(event);
        if let Some(o) = &mut self.origin {
            let span = source(o);
            o.sources.push(span);
        }
    }

    /// Notes that the current line was content of the innermost open leaf or container.
    #[inline(always)]
    fn note_content(&mut self) {
        if let Some(o) = &mut self.origin {
            o.last_content_end = o.line.end;
        }
    }

    #[inline(always)]
    fn note_leaf_content(&mut self) {
        if let Some(o) = &mut self.origin {
            o.leaf.end = o.line.end;
            o.last_content_end = o.line.end;
        }
    }

    fn parent_list(&self) -> Option<usize> {
        match self.path.last() {
            Some(Frame::Item { list, .. }) => Some(*list),
            _ => None,
        }
    }

    fn loosen(&mut self, list: usize) {
        if let Block::Item { position, .. } = &mut self.events[list] {
            *position = Position::First { tight: false };
        }
    }

    /// How many whole frames `s` continues, and how many markers of the next quote run.
    fn match_path(&self, s: &[u8], pos: &mut Pos) -> (usize, usize) {
        let depth = self.path.len();
        for (i, frame) in self.path.iter().enumerate() {
            match *frame {
                Frame::Quote { count, .. } => {
                    for k in 0..count {
                        let q = indent(s, *pos, 3);
                        if q.spare > 0 || s.get(q.at) != Some(&b'>') {
                            return (i, k);
                        }
                        *pos = past_marker(s, q, 1);
                    }
                }
                Frame::Item { pad, item, .. } => {
                    // An empty item cannot absorb content after a blank line.
                    if self.separated
                        && item + 1 == self.events.len()
                        && matches!(self.leaf, Leaf::Idle)
                        && !all_blank(&s[pos.at.min(s.len())..])
                    {
                        return (i, 0);
                    }
                    let c = indent(s, *pos, pad);
                    let short = c.col - pos.col < pad;
                    // A blank line crosses all remaining lists at once, but not a quote.
                    if c.at >= s.len() && i >= self.quote_depth && (i + 1 == depth || short) {
                        *pos = c;
                        return (depth, 0);
                    }
                    if short && c.at < s.len() {
                        return (i, 0);
                    }
                    *pos = c;
                }
            }
        }
        (depth, 0)
    }

    /// Extends the source range of the container at `at` to its last content and returns the
    /// empty range that its closing event covers.
    fn close_source(&mut self, at: usize, extend: bool) -> Span {
        let Some(o) = &mut self.origin else {
            return 0..0;
        };
        let open = &mut o.sources[o.open_events[at]];
        let end = open.end.max(o.last_content_end);
        if extend {
            open.end = end;
        }
        end..end
    }

    fn close_path(&mut self, depth: usize, keep: usize) {
        let mut at = self.path.len();
        while at > depth {
            at -= 1;
            match self.path[at] {
                Frame::Quote { previous, count } => {
                    // Blanks inside a closed quote cannot loosen an enclosing list.
                    self.separated = false;
                    let part = at == depth && keep > 0;
                    let end = self.close_source(at, !part);
                    if part {
                        self.push_event(Block::EndQuote(count - keep), |_| end);
                        self.path[at] = Frame::Quote {
                            previous,
                            count: keep,
                        };
                        at += 1;
                        break;
                    }
                    self.push_event(Block::EndQuote(count), |_| end);
                    self.quote_depth = previous;
                }
                Frame::Item { list, .. } => {
                    let end = self.close_source(at, true);
                    if let Block::Item { kind, .. } = self.events[list] {
                        match self.events.last_mut() {
                            Some(Block::EndList { kind: prev, count })
                                if (*prev == List::Bullet) == (kind == List::Bullet) =>
                            {
                                *prev = kind;
                                *count += 1;
                            }
                            _ => self.push_event(Block::EndList { kind, count: 1 }, |_| end),
                        }
                    }
                }
            }
        }
        self.path.truncate(at);
        if let Some(o) = &mut self.origin {
            o.open_events.truncate(at);
        }
    }

    /// Ends a paragraph at `end`, as a heading when `level` is set. Leading reference
    /// definitions are taken out first; returns false if nothing else was there.
    fn finish_para(&mut self, end: usize, level: u8, refs: &mut RefBook) -> bool {
        let mut st = self.start;
        if st + 2 < end && self.text[st] == b'[' {
            st += refs.take_definitions(&self.text[st..end]);
        }
        let mut en = end;
        while en > st && is_space(self.text[en - 1]) {
            en -= 1;
        }
        self.leaf = Leaf::Idle;
        if en == st {
            return false;
        }
        if level != 0 {
            self.push_event(
                Block::Heading {
                    level,
                    text: st..en,
                },
                |o| {
                    let start = map_span(&o.runs, st..st, o.line.start).start;
                    start..start.max(o.line.end)
                },
            );
            return true;
        }
        let parent = self.parent_list();
        if parent.is_some()
            && self.flavor != Flavor::CommonMark
            && let Some(Block::Item { task, .. }) = self.events.last_mut()
            && let [b'[', mark @ (b' ' | b'x' | b'X'), b']', b' ' | b'\t', ..] = self.text[st..en]
        {
            *task = if mark == b' ' {
                Task::Unchecked
            } else {
                Task::Checked
            };
            st += 4;
        }
        self.push_event(
            Block::Para {
                text: st..en,
                parent,
            },
            |o| map_span(&o.runs, st..en, o.line.start),
        );
        true
    }

    fn close_leaf(&mut self, refs: &mut RefBook) {
        let text = self.start..self.text.len();
        let event = match std::mem::replace(&mut self.leaf, Leaf::Idle) {
            Leaf::Idle => return,
            Leaf::Para { .. } => {
                self.finish_para(text.end, 0, refs);
                return;
            }
            Leaf::Indented { end } => Block::Code {
                info: 0..0,
                text: self.start..end,
            },
            Leaf::Fence { info, .. } => Block::Code { info, text },
            Leaf::Raw(_) => Block::Raw(text),
            Leaf::Table { columns, body } => Block::Table {
                text,
                columns,
                body,
            },
        };
        self.push_event(event, |o| o.leaf.clone());
    }

    /// Closes everything at the end of the input.
    pub fn finish(&mut self, refs: &mut RefBook) {
        self.close_leaf(refs);
        self.close_path(0, 0);
    }

    fn code_line(&mut self, s: &[u8], pos: Pos) {
        self.push_line(s, indent(s, pos, 4));
        self.leaf = Leaf::Indented {
            end: self.text.len(),
        };
        if let Some(o) = &mut self.origin {
            o.leaf.end = o.line.end;
        }
    }

    fn begin_item(&mut self, s: &[u8], pos: Pos, first: Pos, m: Marker, peer: bool) -> Pos {
        let after = Pos {
            at: first.at + m.width,
            col: first.col + m.width,
            spare: 0,
        };
        let mut body = indent(s, after, 5);
        let mut pad = body.col - after.col;
        if pad == 0 || pad > 4 || body.at == s.len() {
            pad = 1;
            body = indent(s, after, 1);
        }
        let mut item = self.events.len();
        let mut list = item;
        let mut kind = m.kind;
        let closing = if peer {
            self.close_source(self.path.len() - 1, true)
        } else {
            0..0
        };
        if peer
            && let Some(Frame::Item {
                list: l, item: p, ..
            }) = self.path.pop()
        {
            list = l;
            if let Block::Item {
                kind: List::Ordered(n),
                ..
            } = self.events[p]
            {
                kind = List::Ordered(n + 1);
            }
            if let Some(o) = &mut self.origin {
                o.open_events.pop();
            }
            self.push_event(Block::EndItem, |_| closing);
            if self.separated {
                self.loosen(list);
            }
            item = self.events.len();
        }
        let position = if peer {
            Position::Next
        } else {
            Position::First { tight: true }
        };
        self.push_event(
            Block::Item {
                kind,
                position,
                task: Task::None,
            },
            |o| o.line.start + first.at..o.line.end,
        );
        if let Some(o) = &mut self.origin {
            o.open_events.push(item);
        }
        self.path.push(Frame::Item {
            list,
            item,
            pad: after.col - pos.col + pad,
            delim: m.delim,
        });
        body
    }

    fn begin_blocks(&mut self, s: &[u8], start: Pos, root: Root, peer: bool) {
        let Root {
            mut first,
            mut open,
            mut ruled_out,
        } = root;
        let mut pos = start;
        let mut sibling = peer;
        if let Opening::List(m) = open
            && m.kind == List::Bullet
        {
            // A chain of bullets would otherwise grow the container stack step by step.
            let chain = s[first.at..]
                .as_chunks::<2>()
                .0
                .iter()
                .take_while(|c| **c == [m.delim, b' '])
                .count();
            if chain > 1 {
                self.path.reserve(chain);
                self.events.reserve(chain + 2);
            }
        }
        loop {
            self.start = self.text.len();
            match open {
                Opening::Text => {
                    self.push_line(s, first);
                    self.leaf = Leaf::Para { last: self.start };
                    break;
                }
                Opening::Indented => {
                    if let Some(o) = &mut self.origin {
                        o.leaf.start = o.column(pos);
                    }
                    self.code_line(s, pos);
                    break;
                }
                Opening::Rule => {
                    self.push_event(Block::Rule, |o| o.line.start + first.at..o.line.end);
                    break;
                }
                Opening::Heading(level, st, en) => {
                    let text = self.store(&s[st..en], st);
                    self.push_event(Block::Heading { level, text }, |o| {
                        o.line.start + first.at..o.line.end
                    });
                    break;
                }
                Opening::Fence(f) => {
                    let info = self.store(&s[f.info..], f.info);
                    if let Some(o) = &mut self.origin {
                        o.leaf = o.line.start + first.at..o.line.end;
                    }
                    self.start = self.text.len();
                    self.leaf = Leaf::Fence {
                        ch: f.ch,
                        count: f.run,
                        indent: first.col - pos.col,
                        info,
                    };
                    break;
                }
                Opening::Raw(kind) => {
                    self.push_line(s, pos);
                    if let Some(o) = &mut self.origin {
                        o.leaf = o.column(pos)..o.line.end;
                    }
                    if raw::block_closes(kind, &s[first.at..]) {
                        self.push_event(Block::Raw(self.start..self.text.len()), |o| {
                            o.leaf.clone()
                        });
                    } else {
                        self.leaf = Leaf::Raw(kind);
                    }
                    break;
                }
                Opening::Quote => {
                    let mut count = 1;
                    pos = past_marker(s, first, 1);
                    loop {
                        let q = indent(s, pos, 3);
                        if q.spare > 0 || s.get(q.at) != Some(&b'>') {
                            break;
                        }
                        pos = past_marker(s, q, 1);
                        count += 1;
                    }
                    let event = self.events.len();
                    self.push_event(Block::Quote(count), |o| o.line.start + first.at..o.line.end);
                    if let Some(o) = &mut self.origin {
                        o.open_events.push(event);
                    }
                    self.path.push(Frame::Quote {
                        previous: self.quote_depth,
                        count,
                    });
                    self.quote_depth = self.path.len();
                }
                Opening::List(m) => pos = self.begin_item(s, pos, first, m, sibling),
            }
            self.separated = false;
            sibling = false;
            first = skip_indent(s, pos);
            if first.at == s.len() {
                break;
            }
            open = if first.col - pos.col < 4 && plain_line_start(s[first.at]) {
                Opening::Text
            } else {
                opening(s, pos, first, Context::Block, &mut ruled_out)
            };
        }
        self.separated = false;
        self.note_content();
    }

    /// Starts the block that `scan_line` handed back.
    pub fn begin_root(&mut self, s: &[u8], root: Root) {
        self.begin_blocks(s, Pos::default(), root, false);
    }

    /// Whether an open literal block consumes the line.
    fn literal_line(&mut self, s: &[u8], pos: Pos, first: Pos, refs: &mut RefBook) -> bool {
        let blank = first.at == s.len();
        match self.leaf {
            Leaf::Fence {
                ch,
                count,
                indent: margin,
                ..
            } => {
                if !blank && first.col - pos.col <= 3 && s[first.at] == ch {
                    let n = run_len(s, first.at, ch);
                    if n >= count && all_blank(&s[first.at + n..]) {
                        self.note_leaf_content();
                        self.close_leaf(refs);
                        return true;
                    }
                }
                self.push_line(s, indent(s, pos, margin));
                self.note_leaf_content();
                true
            }
            Leaf::Raw(kind) => {
                if blank && kind == RawBlock::Blank {
                    return false;
                }
                self.push_line(s, pos);
                self.note_leaf_content();
                if raw::block_closes(kind, &s[pos.at..]) {
                    self.close_leaf(refs);
                }
                true
            }
            Leaf::Indented { .. } => {
                // Trailing blank lines count only if the code resumes.
                if blank {
                    self.push_line(s, indent(s, pos, 4));
                    self.separated = true;
                    return true;
                }
                if first.col - pos.col < 4 {
                    return false;
                }
                self.code_line(s, pos);
                self.note_content();
                self.separated = false;
                true
            }
            _ => false,
        }
    }

    /// A delimiter row turns the paragraph's last line into a table header.
    fn may_table(&mut self, last: usize, line: &[u8], off: usize, refs: &mut RefBook) -> bool {
        if self.flavor == Flavor::CommonMark
            || (last != self.start && self.flavor != Flavor::Gfm)
            || !matches!(line[0], b'|' | b'-' | b':')
        {
            return false;
        }
        let header = &self.text[last..self.text.len() - 1];
        if memchr::memchr(b'|', header).is_none() {
            return false;
        }
        let (heads, rules) = (&mut self.heads, &mut self.rules);
        split_row(header, heads);
        if heads.len() == 1 && !has_pipe(header) {
            return false;
        }
        split_row(line, rules);
        if heads.len() != rules.len() {
            return false;
        }
        let start = self.columns.len();
        for (cell, rule) in heads.drain(..).zip(rules.drain(..)) {
            let Some(align) = align_of(&line[rule]) else {
                self.columns.truncate(start);
                return false;
            };
            self.columns.push(Column { cell, align });
        }
        if last != self.start {
            self.finish_para(last, 0, refs);
            self.start = last;
        }
        if self.origin.is_some() {
            self.push_tracked(line, Pos::default(), off);
        } else {
            self.push_full_line(line);
        }
        if let Some(o) = &mut self.origin {
            o.leaf = map_span(&o.runs, last..last, o.line.start).start..o.line.end;
            o.last_content_end = o.line.end;
        }
        self.leaf = Leaf::Table {
            columns: start..self.columns.len(),
            body: self.text.len() - last,
        };
        true
    }

    pub fn scan_line(&mut self, s: &[u8], refs: &mut RefBook) -> Option<Root> {
        let mut pos = Pos::default();
        if std::mem::take(&mut self.first_line) && s.starts_with(b"\xef\xbb\xbf") {
            pos.at = 3;
        }
        let (matched, keep) = self.match_path(s, &mut pos);
        let full = matched == self.path.len();
        let first = skip_indent(s, pos);
        if full && self.literal_line(s, pos, first, refs) {
            return None;
        }
        if first.at == s.len() {
            self.close_leaf(refs);
            self.close_path(matched, keep);
            if let Some(o) = &mut self.origin {
                for i in &o.open_events[..self.quote_depth] {
                    let quote = &mut o.sources[*i];
                    quote.end = quote.end.max(o.line.end);
                }
            }
            self.separated = self.parent_list().is_some();
            return None;
        }
        let at = first.at;
        if full
            && first.col - pos.col <= 3
            && let Leaf::Para { last } = self.leaf
        {
            if self.may_table(last, &s[at..], at, refs) {
                return None;
            }
            let run = run_len(s, at, s[at]);
            if matches!(s[at], b'=' | b'-') && all_blank(&s[at + run..]) {
                let level = if s[at] == b'=' { 1 } else { 2 };
                if !self.finish_para(self.text.len(), level, refs) {
                    // Only definitions came before the underline.
                    self.start = self.text.len();
                    if level == 2 && run >= 3 {
                        self.push_event(Block::Rule, |o| o.line.start + at..o.line.end);
                    } else {
                        self.push_line(s, first);
                        self.leaf = Leaf::Para { last: self.start };
                    }
                }
                self.note_content();
                return None;
            }
        }
        let para = matches!(self.leaf, Leaf::Para { .. });
        let context = match (para, full) {
            (false, _) => Context::Block,
            (true, true) => Context::Continuation,
            (true, false) => Context::Lazy,
        };
        let mut ruled_out = 0;
        let shallow = first.col - pos.col < 4;
        let open = match s[at..] {
            [b, ..] if shallow && plain_line_start(b) => Opening::Text,
            [b @ (b'-' | b'*' | b'+'), b' ', c, ..] if shallow && c != b && !is_blank(c) => {
                Opening::List(Marker {
                    kind: List::Bullet,
                    delim: b,
                    width: 1,
                })
            }
            _ => opening(s, pos, first, context, &mut ruled_out),
        };
        if matches!(open, Opening::Text) {
            if para {
                self.leaf = Leaf::Para {
                    last: self.text.len(),
                };
                self.push_line(s, first);
                self.note_content();
                return None;
            }
            if full
                && matches!(self.leaf, Leaf::Table { .. })
                && (self.flavor == Flavor::Gfm || has_pipe(&s[at..]))
            {
                self.push_line(s, first);
                self.note_leaf_content();
                return None;
            }
        }
        self.close_leaf(refs);
        let peer = match (full, open, self.path.get(matched)) {
            (false, Opening::List(m), Some(Frame::Item { delim, .. })) => m.delim == *delim,
            _ => false,
        };
        self.close_path(matched + usize::from(peer), keep);
        let root = Root {
            first,
            open,
            ruled_out,
        };
        if self.path.is_empty() && !self.events.is_empty() {
            return Some(root);
        }
        if !peer
            && self.separated
            && let Some(list) = self.parent_list()
        {
            self.loosen(list);
        }
        self.begin_blocks(s, pos, root, peer);
        None
    }
}

/// Next unescaped `|` of `s[from..to]` outside code spans, or `to`. `base` is where the row
/// starts: `ticks` only looks for code spans from there on.
fn next_pipe(
    s: &[u8],
    base: usize,
    from: usize,
    to: usize,
    may_escape: bool,
    ticks: &mut TickScan,
) -> usize {
    let mut i = from;
    while let Some(k) = memchr::memchr2(b'|', b'`', &s[i..to]) {
        let hit = i + k;
        if may_escape && escaped_at(s, hit) {
            i = hit + 1;
        } else if s[hit] == b'|' {
            return hit;
        } else {
            let row = &s[base..to];
            let n = run_len(row, hit - base, b'`');
            i = ticks.closer(row, hit - base, n).map_or(hit, |k| base + k) + n;
        }
    }
    to
}

fn has_pipe(s: &[u8]) -> bool {
    next_pipe(s, 0, 0, s.len(), true, &mut TickScan::default()) < s.len()
}

#[inline(always)]
pub fn trim_spaces(s: &[u8], mut st: usize, mut en: usize) -> (usize, usize) {
    while st < en && is_space(s[st]) {
        st += 1;
    }
    while en > st && is_space(s[en - 1]) {
        en -= 1;
    }
    (st, en)
}

/// Splits a table row into trimmed cells. Escaped pipes and pipes inside code spans stay in
/// their cell.
pub fn split_row(s: &[u8], out: &mut Vec<Span>) {
    split_row_at(s, 0, s.len(), true, out);
}

/// Splits the row `s[from..to]` into spans of `s`. Without `may_escape` the row has no
/// backslash. Pipes and backticks are found 32 bytes at a time; a code span that opens with more
/// than one backtick, or never closes, sends the rest of the row to `next_pipe`.
pub fn split_row_at(s: &[u8], from: usize, to: usize, may_escape: bool, out: &mut Vec<Span>) {
    out.clear();
    let mut cell = |st: usize, en: usize| {
        let (st, en) = trim_spaces(s, st, en);
        out.push(st..en);
    };
    let escaped = |i: usize| may_escape && escaped_at(s, i);
    let (mut st, mut en) = trim_blanks(s, from, to);
    if st < en && s[st] == b'|' {
        st += 1;
    }
    if en > st && s[en - 1] == b'|' && !escaped(en - 1) {
        en -= 1;
    }
    let row = &s[..en];
    let mut seg = st;
    // Bytes before `skip` belong to a code span.
    let mut skip = st;
    let mut p = st;
    let mut simple = true;
    'row: while p < en {
        let mut m = if en - p >= 32 {
            let v = load32(row, p);
            v.map(|v| v.eq(V16::splat(b'|')).or(v.eq(V16::splat(b'`'))))
                .mask()
        } else {
            let tail = row[p..].iter().enumerate();
            tail.fold(0, |m, (i, b)| m | u32::from(matches!(b, b'|' | b'`')) << i)
        };
        while m != 0 {
            let hit = p + tz(m);
            m &= m - 1;
            if hit < skip || escaped(hit) {
                continue;
            }
            if row[hit] == b'|' {
                cell(seg, hit);
                seg = hit + 1;
                continue;
            }
            let close = find(row, hit + 1, en, b'`');
            if close == en || close == hit + 1 || row.get(close + 1) == Some(&b'`') {
                simple = false;
                break 'row;
            }
            skip = close + 1;
        }
        p = (p + 32).max(skip);
    }
    if !simple {
        let mut ticks = TickScan::default();
        loop {
            let hit = next_pipe(s, st, seg, en, may_escape, &mut ticks);
            if hit == en {
                break;
            }
            cell(seg, hit);
            seg = hit + 1;
        }
    }
    cell(seg, en);
}

fn align_of(cell: &[u8]) -> Option<Align> {
    let left = cell.first() == Some(&b':');
    let rest = &cell[usize::from(left)..];
    let right = rest.last() == Some(&b':');
    let rest = &rest[..rest.len() - usize::from(right)];
    if rest.is_empty() || rest.iter().any(|b| *b != b'-') {
        return None;
    }
    Some(match (left, right) {
        (true, true) => Align::Center,
        (false, true) => Align::Right,
        (true, false) => Align::Left,
        (false, false) => Align::None,
    })
}

/// Pads a ragged row to the header width, within a cumulative allowance: a wide header followed
/// by many one-cell rows must not expand to rows x columns.
pub fn row_width(cols: usize, present: usize, through: usize, padded: &mut usize) -> usize {
    if present >= cols {
        return cols;
    }
    let missing = cols - present;
    if *padded + missing > 1024 + (through >> 3) {
        return present;
    }
    *padded += missing;
    cols
}

/// Copies a cell without the backslashes that escape its pipes.
pub fn unescape_pipes(cell: &[u8], out: &mut Vec<u8>) {
    let mut seg = 0;
    for hit in memchr::memchr_iter(b'|', cell) {
        if hit > 0 && escaped_at(cell, hit) {
            out.extend_from_slice(&cell[seg..hit - 1]);
            out.push(b'|');
            seg = hit + 1;
        }
    }
    out.extend_from_slice(&cell[seg..]);
}

#[cfg(test)]
pub mod testing {
    //! Private helpers for the translated tests.
    pub use super::Pos as Column;

    pub fn indent(s: &[u8], pos: Column, limit: usize) -> Column {
        super::indent(s, pos, limit)
    }
    pub fn skip_indent(s: &[u8], pos: Column) -> Column {
        super::skip_indent(s, pos)
    }
    pub fn thematic(s: &[u8], at: usize, ruled_out: &mut usize) -> bool {
        super::thematic(s, at, ruled_out)
    }
}
