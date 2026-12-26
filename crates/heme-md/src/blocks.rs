//! Block structure: container matching, leaf blocks and pipe tables. Works on one line at a time
//! and appends events whose spans index the normalized `text`.
use crate::Flavor;
use crate::bytes::*;
use crate::inline::TickScan;
use crate::raw::{self, RawBlock};
use crate::reference::RefBook;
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
struct Pos {
    at: usize,
    col: usize,
    spare: usize,
}

fn indent(s: &[u8], pos: Pos, limit: usize) -> Pos {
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

/// Whether a line starting with `b` can only be paragraph text.
pub fn plain_line_start(b: u8) -> bool {
    !matches!(
        b,
        b'\t' | b' ' | b'#' | b'*' | b'+' | b'-' | b'0'
            ..=b'9' | b':' | b'<' | b'=' | b'>' | b'_' | b'`' | b'|' | b'~'
    )
}

/// Returned when a line opens a new top-level block while finished events are still queued, so
/// that they can be emitted first.
pub struct Root {
    first: Pos,
    open: Opening,
    ruled_out: usize,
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
    /// A blank line was seen since the last content of the innermost list.
    separated: bool,
    first_line: bool,
    flavor: Flavor,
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
            separated: false,
            first_line: true,
            flavor,
        }
    }

    /// Whether every block is closed.
    pub fn at_root(&self) -> bool {
        self.path.is_empty() && matches!(self.leaf, Leaf::Idle)
    }

    /// Whether the next line starts a top-level block and nothing is queued before it.
    pub fn is_fresh(&self) -> bool {
        self.at_root() && self.events.is_empty() && !self.first_line
    }

    pub fn clear_events(&mut self) {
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

    /// Consumes a line that needs no container matching. Returns false if the full scan has to
    /// run. `skip_literal` drops code and table rows, which cannot define references.
    pub fn quick_line(&mut self, s: &[u8], skip_literal: bool) -> bool {
        if !self.path.is_empty() || self.first_line {
            return false;
        }
        match self.leaf {
            Leaf::Para { .. } if s.first().is_some_and(|b| plain_line_start(*b)) => {
                self.leaf = Leaf::Para {
                    last: self.text.len(),
                };
                self.push_line(s, Pos::default());
                true
            }
            Leaf::Fence { ch, indent: 0, .. } => {
                let k = s.iter().take(3).take_while(|b| **b == b' ').count();
                if s.get(k) == Some(&ch) {
                    return false;
                }
                if !skip_literal {
                    self.push_line(s, Pos::default());
                }
                true
            }
            Leaf::Table { .. } if s.first() == Some(&b'|') => {
                if !skip_literal {
                    self.push_line(s, Pos::default());
                }
                true
            }
            _ => false,
        }
    }

    fn push_line(&mut self, s: &[u8], pos: Pos) {
        self.text.resize(self.text.len() + pos.spare, b' ');
        self.text.extend_from_slice(&s[pos.at.min(s.len())..]);
        self.text.push(b'\n');
    }

    fn store(&mut self, s: &[u8]) -> Span {
        let start = self.text.len();
        self.text.extend_from_slice(s);
        start..self.text.len()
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

    fn close_path(&mut self, depth: usize, keep: usize) {
        while self.path.len() > depth {
            let at = self.path.len() - 1;
            match self.path[at] {
                Frame::Quote { previous, count } => {
                    // Blanks inside a closed quote cannot loosen an enclosing list.
                    self.separated = false;
                    if at == depth && keep > 0 {
                        self.events.push(Block::EndQuote(count - keep));
                        self.path[at] = Frame::Quote {
                            previous,
                            count: keep,
                        };
                        return;
                    }
                    self.events.push(Block::EndQuote(count));
                    self.quote_depth = previous;
                }
                Frame::Item { list, .. } => {
                    if let Block::Item { kind, .. } = self.events[list] {
                        match self.events.last_mut() {
                            Some(Block::EndList { kind: prev, count })
                                if (*prev == List::Bullet) == (kind == List::Bullet) =>
                            {
                                *prev = kind;
                                *count += 1;
                            }
                            _ => self.events.push(Block::EndList { kind, count: 1 }),
                        }
                    }
                }
            }
            self.path.pop();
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
            self.events.push(Block::Heading {
                level,
                text: st..en,
            });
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
        self.events.push(Block::Para {
            text: st..en,
            parent,
        });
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
        self.events.push(event);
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
            self.events.push(Block::EndItem);
            if self.separated {
                self.loosen(list);
            }
            item = self.events.len();
        }
        self.events.push(Block::Item {
            kind,
            position: if peer {
                Position::Next
            } else {
                Position::First { tight: true }
            },
            task: Task::None,
        });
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
        loop {
            self.start = self.text.len();
            match open {
                Opening::Text => {
                    self.push_line(s, first);
                    self.leaf = Leaf::Para { last: self.start };
                    break;
                }
                Opening::Indented => {
                    self.code_line(s, pos);
                    break;
                }
                Opening::Rule => {
                    self.events.push(Block::Rule);
                    break;
                }
                Opening::Heading(level, st, en) => {
                    let text = self.store(&s[st..en]);
                    self.events.push(Block::Heading { level, text });
                    break;
                }
                Opening::Fence(f) => {
                    let info = self.store(&s[f.info..]);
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
                    if raw::block_closes(kind, &s[first.at..]) {
                        self.events.push(Block::Raw(self.start..self.text.len()));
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
                    self.events.push(Block::Quote(count));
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
            first = indent(s, pos, usize::MAX);
            if first.at == s.len() {
                break;
            }
            open = opening(s, pos, first, Context::Block, &mut ruled_out);
        }
        self.separated = false;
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
                        self.close_leaf(refs);
                        return true;
                    }
                }
                self.push_line(s, indent(s, pos, margin));
                true
            }
            Leaf::Raw(kind) => {
                if blank && kind == RawBlock::Blank {
                    return false;
                }
                self.push_line(s, pos);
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
                self.separated = false;
                true
            }
            _ => false,
        }
    }

    /// A delimiter row turns the paragraph's last line into a table header.
    fn may_table(&mut self, last: usize, line: &[u8], refs: &mut RefBook) -> bool {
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
        let (mut heads, mut rules) = (vec![], vec![]);
        split_row(header, &mut heads);
        if heads.len() == 1 && !has_pipe(header) {
            return false;
        }
        split_row(line, &mut rules);
        if heads.len() != rules.len() {
            return false;
        }
        let start = self.columns.len();
        for (cell, rule) in heads.into_iter().zip(rules) {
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
        self.push_line(line, Pos::default());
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
        let first = indent(s, pos, usize::MAX);
        if full && self.literal_line(s, pos, first, refs) {
            return None;
        }
        if first.at == s.len() {
            self.close_leaf(refs);
            self.close_path(matched, keep);
            self.separated = self.parent_list().is_some();
            return None;
        }
        let at = first.at;
        if full
            && first.col - pos.col <= 3
            && let Leaf::Para { last } = self.leaf
        {
            if self.may_table(last, &s[at..], refs) {
                return None;
            }
            let run = run_len(s, at, s[at]);
            if matches!(s[at], b'=' | b'-') && all_blank(&s[at + run..]) {
                let level = if s[at] == b'=' { 1 } else { 2 };
                if !self.finish_para(self.text.len(), level, refs) {
                    // Only definitions came before the underline.
                    self.start = self.text.len();
                    if level == 2 && run >= 3 {
                        self.events.push(Block::Rule);
                    } else {
                        self.push_line(s, first);
                        self.leaf = Leaf::Para { last: self.start };
                    }
                }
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
        let open = opening(s, pos, first, context, &mut ruled_out);
        if matches!(open, Opening::Text) {
            if para {
                self.leaf = Leaf::Para {
                    last: self.text.len(),
                };
                self.push_line(s, first);
                return None;
            }
            if full
                && matches!(self.leaf, Leaf::Table { .. })
                && (self.flavor == Flavor::Gfm || has_pipe(&s[at..]))
            {
                self.push_line(s, first);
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

/// Next unescaped `|` outside code spans, or `s.len()`.
fn next_pipe(s: &[u8], from: usize, ticks: &mut TickScan) -> usize {
    let mut i = from;
    while let Some(k) = memchr::memchr2(b'|', b'`', &s[i..]) {
        let hit = i + k;
        if escaped_at(s, hit) {
            i = hit + 1;
        } else if s[hit] == b'|' {
            return hit;
        } else {
            let n = run_len(s, hit, b'`');
            i = ticks.closer(s, hit, n).unwrap_or(hit) + n;
        }
    }
    s.len()
}

fn has_pipe(s: &[u8]) -> bool {
    next_pipe(s, 0, &mut TickScan::default()) < s.len()
}

/// Splits a table row into trimmed cells. Escaped pipes and pipes inside code spans stay in
/// their cell.
pub fn split_row(s: &[u8], out: &mut Vec<Span>) {
    out.clear();
    let (mut st, mut en) = trim_blanks(s, 0, s.len());
    if st < en && s[st] == b'|' {
        st += 1;
    }
    if en > st && s[en - 1] == b'|' && !escaped_at(s, en - 1) {
        en -= 1;
    }
    // Backslashes before the row's own start still count for escapes, so keep the prefix but
    // look for code spans only from `st`.
    let row = &s[st..en];
    let mut ticks = TickScan::default();
    let mut from = 0;
    loop {
        let hit = next_pipe(row, from, &mut ticks);
        let (mut a, mut b) = (st + from, st + hit);
        while a < b && is_space(s[a]) {
            a += 1;
        }
        while b > a && is_space(s[b - 1]) {
            b -= 1;
        }
        out.push(a..b);
        if hit == row.len() {
            return;
        }
        from = hit + 1;
    }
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
