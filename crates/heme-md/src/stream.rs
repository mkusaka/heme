//! Streaming driver: splits input into lines, feeds the block scanner and emits finished
//! top-level blocks. A block that may use a later reference definition waits for the end of the
//! input, unless the caller can index the definitions first and then replay the bytes.
use crate::Flavor;
use crate::ansi::Ansi;
use crate::blocks::{Block, Blocks, Hold, Quick, atx_open, plain_line_start};
use crate::bytes::*;
use crate::ctl::{self, Pending, Strip};
use crate::events::{Batch, Inlines, Sink};
use crate::html::{Html, Options};
use crate::inline::Inline;
use crate::reference::inline_target_spans;
use crate::simd::{V16, load32, mask64};
use std::mem::take;

enum Output {
    Html(Html),
    Ansi(Ansi),
    /// Blocks go to the sink of an `EventStream`.
    Events,
}

/// Sink of a renderer that writes bytes instead.
fn ignore(_: Batch<'_>, _: &mut Inlines<'_>) {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Streaming,
    /// Everything waits for the end of the input.
    Deferred,
    /// Collects definitions and writes nothing.
    Index,
    /// All definitions are known.
    Indexed,
}

pub struct Renderer {
    output: Output,
    pass: Pass,
    blocks: Blocks,
    inline: Inline,
    pending: Pending,
    /// An unterminated line from earlier chunks.
    partial: Vec<u8>,
    after_cr: bool,
    clean: Vec<u8>,
    /// Scratch buffers of `Inlines`.
    code: Vec<u8>,
    cell: Vec<u8>,
}

/// Parser state at the start of a replayable byte range.
pub struct Bookmark {
    blocks: Blocks,
    pending: Pending,
    partial: Vec<u8>,
    after_cr: bool,
}

/// Line ends of a chunk, found 64 bytes at a time.
struct Lines {
    base: usize,
    /// Line feeds of the block at `base` that are not consumed yet.
    mask: u64,
    ahead: usize,
}

enum Next {
    /// Offset of a line feed.
    Line(usize),
    /// A CR comes within the next block, so lines have to be split another way.
    Cr,
    /// No complete line is left.
    End,
}

impl Lines {
    fn new(start: usize) -> Self {
        Lines {
            base: start,
            mask: 0,
            ahead: start,
        }
    }

    #[inline(always)]
    fn next(&mut self, s: &[u8]) -> Next {
        let next = self.peek(s);
        if let Next::Line(_) = next {
            self.skip();
        }
        next
    }

    /// Consumes the line feed that `peek` returned.
    #[inline(always)]
    fn skip(&mut self) {
        self.mask &= self.mask - 1;
    }

    #[inline(always)]
    fn peek(&mut self, s: &[u8]) -> Next {
        if self.mask == 0 {
            if !self.refill(s) {
                return Next::Cr;
            }
            if self.mask == 0 {
                return Next::End;
            }
        }
        Next::Line(self.base + self.mask.trailing_zeros() as usize)
    }

    /// Finds the next block with a line feed. Returns false at a block with a CR, without moving
    /// past it.
    #[inline(always)]
    fn refill(&mut self, s: &[u8]) -> bool {
        let (lf, cr) = (V16::splat(b'\n'), V16::splat(b'\r'));
        while s.len() - self.ahead >= 64 {
            let (a, b) = (load32(s, self.ahead), load32(s, self.ahead + 32));
            let is_cr = a.map(|v| v.eq(cr)).or(b.map(|v| v.eq(cr)));
            if is_cr.any() {
                return false;
            }
            let (a, b) = (a.map(|v| v.eq(lf)), b.map(|v| v.eq(lf)));
            self.base = self.ahead;
            self.mask = mask64([a.0, a.1, b.0, b.1]);
            if self.mask != 0 {
                self.ahead += 64;
                return true;
            }
            self.ahead += 64;
        }
        let mut mask = 0;
        for (k, b) in s[self.ahead..].iter().enumerate() {
            match b {
                b'\r' => return false,
                b'\n' => mask |= 1 << k,
                _ => {}
            }
        }
        self.base = self.ahead;
        self.mask = mask;
        self.ahead = s.len();
        true
    }
}

/// Whether a bracket in `s` may need a definition. A plain inline link wins over one.
fn may_need_definition(s: &[u8]) -> bool {
    let has = |s: &[u8], b| memchr::memchr(b, s).is_some();
    let mut i = 0;
    while let Some(k) = memchr::memchr(b'[', &s[i..]) {
        let close = find_special(s, i + k + 1, s.len());
        if close == s.len() {
            return false;
        }
        if s[close] != b']' || s.get(close + 1) != Some(&b'(') {
            return has(&s[close..], b']');
        }
        let Some(target) = inline_target_spans(s, close + 1) else {
            return true;
        };
        // If the opener was itself literal, a bracket in the target could start a reference.
        if has(&s[close + 2..target.close], b'[') {
            return true;
        }
        i = target.close + 1;
    }
    false
}

fn maybe_reference(b: &Blocks) -> bool {
    let s = &b.text[..];
    memchr::memchr(b'[', s).is_some()
        && b.events.iter().any(|event| match event {
            Block::Para { text, .. } | Block::Heading { text, .. } => {
                may_need_definition(&s[text.clone()])
            }
            // A cell can end before the closing parenthesis.
            Block::Table { text, .. } => {
                let s = &s[text.clone()];
                memchr::memchr(b'[', s).is_some_and(|k| memchr::memchr(b']', &s[k..]).is_some())
            }
            _ => false,
        })
}

impl Renderer {
    fn new(output: Output, flavor: Flavor) -> Self {
        Renderer {
            output,
            pass: Pass::Streaming,
            blocks: Blocks::new(flavor),
            inline: Inline::new(flavor),
            pending: Pending::None,
            partial: vec![],
            after_cr: false,
            clean: vec![],
            code: vec![],
            cell: vec![],
        }
    }

    pub fn html(opts: Options) -> Self {
        Self::new(Output::Html(Html::new(opts)), opts.flavor)
    }

    pub fn ansi(width: usize, flavor: Flavor) -> Self {
        Self::new(Output::Ansi(Ansi::new(width)), flavor)
    }

    fn drain(&mut self, out: &mut Vec<u8>, sink: &mut impl Sink) {
        if self.pass == Pass::Deferred {
            return;
        }
        if self.pass == Pass::Streaming && maybe_reference(&self.blocks) {
            self.pass = Pass::Deferred;
            return;
        }
        if self.pass != Pass::Index && !self.blocks.events.is_empty() {
            match &mut self.output {
                Output::Html(h) => h.blocks(out, &self.blocks, &mut self.inline),
                Output::Ansi(a) => a.blocks(out, &self.blocks, &mut self.inline),
                Output::Events => {
                    let mut inlines = Inlines {
                        inline: &mut self.inline,
                        code: &mut self.code,
                        cell: &mut self.cell,
                    };
                    sink(Batch::new(&self.blocks), &mut inlines);
                }
            }
        }
        self.blocks.clear_events();
    }

    fn line(&mut self, s: &[u8], out: &mut Vec<u8>, sink: &mut impl Sink) {
        // Controls go before Markdown can split them at a delimiter.
        if let Output::Ansi(_) = self.output
            && (self.pending != Pending::None || ctl::find_control(s, 0) < s.len())
        {
            let mut clean = take(&mut self.clean);
            clean.clear();
            ctl::strip_into(s, &mut self.pending, Strip::KeepPairs, &mut clean);
            self.parse(&clean, out, sink);
            self.clean = clean;
        } else {
            self.parse(s, out, sink);
        }
    }

    #[inline]
    fn parse(&mut self, s: &[u8], out: &mut Vec<u8>, sink: &mut impl Sink) {
        let hold = match self.pass {
            Pass::Deferred => Hold::All,
            Pass::Index => Hold::Definitions,
            Pass::Streaming | Pass::Indexed => Hold::Nothing,
        };
        match self.blocks.quick_line(s, hold, &mut self.inline.refs) {
            Quick::Done => {}
            Quick::Closed => self.drain(out, sink),
            Quick::No => self.parse_full(s, out, sink),
        }
    }

    fn parse_full(&mut self, s: &[u8], out: &mut Vec<u8>, sink: &mut impl Sink) {
        if let Some(root) = self.blocks.scan_line(s, &mut self.inline.refs) {
            self.drain(out, sink);
            self.blocks.begin_root(s, root);
        }
        if self.blocks.at_root() {
            self.drain(out, sink);
        }
    }

    /// Appends validated input. CR, LF and CRLF each end a line, even across chunks.
    pub fn feed(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        if chunk.is_empty() {
            return;
        }
        let start = usize::from(take(&mut self.after_cr) && chunk[0] == b'\n');
        let i = self.feed_lf(chunk, start, out);
        if i < chunk.len() {
            self.feed_crlf(chunk, i, out);
        }
    }

    /// Line loop for input without CR. Returns the offset of the first line it leaves to
    /// `feed_crlf`, or `chunk.len()`.
    fn feed_lf(&mut self, chunk: &[u8], start: usize, out: &mut Vec<u8>) -> usize {
        let n = chunk.len();
        let ansi = matches!(self.output, Output::Ansi(_));
        let mut lines = Lines::new(start);
        // Lines before this offset need no stripping.
        let mut control = if ansi {
            ctl::find_control(chunk, start)
        } else {
            n
        };
        let mut reserved = self.pass != Pass::Streaming;
        let mut i = start;
        while i < n {
            if !reserved && self.pass == Pass::Deferred {
                reserved = true;
                self.blocks.reserve_tail(n - i);
            }
            let hit = match lines.next(chunk) {
                Next::Line(hit) => hit,
                Next::Cr => return i,
                Next::End => {
                    self.partial.extend_from_slice(&chunk[i..]);
                    return n;
                }
            };
            if !self.partial.is_empty() {
                let mut line = take(&mut self.partial);
                line.extend_from_slice(&chunk[i..hit]);
                self.line(&line, out, &mut ignore);
                line.clear();
                self.partial = line;
                i = hit + 1;
                continue;
            }
            let quiet = !ansi || self.pending == Pending::None;
            if quiet && self.blocks.at_top() {
                if self.pass != Pass::Deferred
                    && self.blocks.is_fresh()
                    && !(ansi && self.blocks.first_line)
                {
                    let mut at = i;
                    if take(&mut self.blocks.first_line)
                        && chunk[i..hit].starts_with(b"\xef\xbb\xbf")
                    {
                        at += 3;
                    }
                    if at == hit {
                        self.blocks.note_blank();
                        i = hit + 1;
                        continue;
                    }
                    if plain_line_start(chunk[at]) && chunk[at] != b'[' {
                        match self.paragraph(chunk, at, hit, &mut lines, out) {
                            Ok(next) => i = next,
                            Err(cr) => return cr,
                        }
                        continue;
                    }
                    if chunk[at] == b'#' && self.heading(&chunk[at..hit], out) {
                        i = hit + 1;
                        continue;
                    }
                    i = at;
                } else if i == hit && self.pass == Pass::Deferred && self.blocks.at_root() {
                    self.blocks.note_blank();
                    i = hit + 1;
                    continue;
                } else if let Some(ch) = self.blocks.flat_fence()
                    && control > hit
                {
                    let end = self.fence_lines(chunk, i, hit, ch, control, &mut lines);
                    if end > i {
                        i = end;
                        continue;
                    }
                }
            }
            if quiet && control >= hit {
                self.parse(&chunk[i..hit], out, &mut ignore);
            } else {
                self.line(&chunk[i..hit], out, &mut ignore);
                if control <= hit {
                    control = ctl::find_control(chunk, hit + 1);
                }
            }
            i = hit + 1;
        }
        n
    }

    /// Writes a top-level heading that is alone on its line. Returns false if the scanner has to
    /// see the line.
    fn heading(&mut self, line: &[u8], out: &mut Vec<u8>) -> bool {
        let Output::Html(html) = &mut self.output else {
            return false;
        };
        let Some((level, st, en)) = atx_open(line, 0) else {
            return false;
        };
        let text = &line[st..en];
        if self.pass == Pass::Streaming && may_need_definition(text) {
            return false;
        }
        if self.pass != Pass::Index {
            html.heading(out, level, text, &mut self.inline);
        }
        self.blocks.note_blank();
        true
    }

    /// Reads a top-level paragraph that starts with the plain line `chunk[at..hit]` and writes it
    /// without queueing it. If something other than a blank line follows, it becomes the open
    /// paragraph of the scanner. Returns the offset after the consumed lines, or as an error the
    /// offset from which a CR needs the other line loop.
    fn paragraph(
        &mut self,
        chunk: &[u8],
        at: usize,
        hit: usize,
        lines: &mut Lines,
        out: &mut Vec<u8>,
    ) -> Result<usize, usize> {
        let mut last = at;
        let mut end = hit;
        // Whether any line ends with a blank, which the plain text test does not look for.
        let mut blanks = is_wide_space(chunk[hit - 1]);
        loop {
            let next = end + 1;
            if next == chunk.len() {
                self.open_para(chunk, at, last, end, out);
                return Ok(next);
            }
            match lines.next(chunk) {
                Next::Line(hit) if hit == next => {
                    self.write_para(chunk, at, last, end, blanks, out);
                    return Ok(hit + 1);
                }
                Next::Line(hit) if plain_line_start(chunk[next]) => {
                    last = next;
                    end = hit;
                    blanks |= is_wide_space(chunk[hit - 1]);
                }
                Next::Line(hit) => {
                    self.open_para(chunk, at, last, end, out);
                    self.line(&chunk[next..hit], out, &mut ignore);
                    return Ok(hit + 1);
                }
                Next::Cr => {
                    self.open_para(chunk, at, last, end, out);
                    return Err(next);
                }
                Next::End => {
                    self.open_para(chunk, at, last, end, out);
                    self.partial.extend_from_slice(&chunk[next..]);
                    return Ok(chunk.len());
                }
            }
        }
    }

    /// Hands the lines `chunk[at..=end]` to the scanner as an open paragraph.
    fn open_para(&mut self, chunk: &[u8], at: usize, last: usize, end: usize, out: &mut Vec<u8>) {
        let lines = &chunk[at..=end];
        let ansi = matches!(self.output, Output::Ansi(_));
        if ansi && ctl::find_control(lines, 0) < lines.len() {
            for line in lines.split_inclusive(|b| *b == b'\n') {
                self.line(&line[..line.len() - 1], out, &mut ignore);
            }
        } else {
            self.blocks.open_para(lines, last - at);
        }
    }

    /// Writes the paragraph `chunk[at..end]`, which a blank line follows.
    fn write_para(
        &mut self,
        chunk: &[u8],
        at: usize,
        last: usize,
        end: usize,
        blanks: bool,
        out: &mut Vec<u8>,
    ) {
        let mut stop = end;
        while stop > at && is_space(chunk[stop - 1]) {
            stop -= 1;
        }
        let para = &chunk[at..stop];
        let gfm = self.inline.flavor == Flavor::Gfm;
        let streaming = self.pass == Pass::Streaming;
        let index = self.pass == Pass::Index;
        match &mut self.output {
            Output::Events => {}
            Output::Html(_) if index || para.is_empty() => {}
            Output::Html(html) => {
                let plain = !blanks
                    && if gfm {
                        is_plain_para_gfm(para)
                    } else {
                        is_plain_para(para, self.inline.flavor == Flavor::CommonMark)
                    };
                if plain {
                    out.reserve(para.len() + 8);
                    out.extend_from_slice(b"<p>");
                    out.extend_from_slice(para);
                    out.extend_from_slice(b"</p>\n");
                } else if !streaming || !may_need_definition(para) {
                    html.paragraph(out, para, &mut self.inline);
                } else {
                    self.blocks.open_para(&chunk[at..=end], last - at);
                    self.parse_full(b"", out, &mut ignore);
                    return;
                }
            }
            Output::Ansi(ansi) => {
                let plain = !blanks && !para.is_empty() && is_plain_ascii(para, gfm, true, false);
                let clean = plain || ctl::find_control(&chunk[..end], at) == end;
                if !clean || !(plain || !streaming || !may_need_definition(para)) {
                    self.open_para(chunk, at, last, end, out);
                    self.line(b"", out, &mut ignore);
                    return;
                }
                if !para.is_empty() && !index {
                    ansi.paragraph(out, para, plain, &mut self.inline);
                }
            }
        }
        self.blocks.note_blank();
    }

    /// Copies the lines of an open top-level fence up to the first that might close it, or that
    /// ends at `limit` or later. Returns the offset after them, or `start` if there are none.
    fn fence_lines(
        &mut self,
        chunk: &[u8],
        start: usize,
        hit: usize,
        ch: u8,
        limit: usize,
        lines: &mut Lines,
    ) -> usize {
        let may_close = |st: usize, hit: usize| {
            let line = &chunk[st..hit];
            let k = line.iter().take(3).take_while(|b| **b == b' ').count();
            line.get(k) == Some(&ch)
        };
        if may_close(start, hit) {
            return start;
        }
        let mut end = hit + 1;
        while let Next::Line(hit) = lines.peek(chunk) {
            if hit >= limit || may_close(end, hit) {
                break;
            }
            lines.skip();
            end = hit + 1;
        }
        if self.pass != Pass::Index {
            self.blocks.push_code(&chunk[start..end]);
        }
        end
    }

    /// Line loop for the rest of a chunk that holds a CR.
    fn feed_crlf(&mut self, chunk: &[u8], start: usize, out: &mut Vec<u8>) {
        let mut reserved = self.pass != Pass::Streaming;
        let mut i = start;
        while i < chunk.len() {
            if !reserved && self.pass == Pass::Deferred {
                reserved = true;
                self.blocks.reserve_tail(chunk.len() - i);
            }
            let Some(k) = memchr::memchr2(b'\n', b'\r', &chunk[i..]) else {
                self.partial.extend_from_slice(&chunk[i..]);
                return;
            };
            let hit = i + k;
            if self.partial.is_empty() {
                self.line(&chunk[i..hit], out, &mut ignore);
            } else {
                let mut line = take(&mut self.partial);
                line.extend_from_slice(&chunk[i..hit]);
                self.line(&line, out, &mut ignore);
                line.clear();
                self.partial = line;
            }
            i = hit + 1;
            if chunk[hit] == b'\r' {
                match chunk.get(i) {
                    None => self.after_cr = true,
                    Some(b'\n') => i += 1,
                    Some(_) => {}
                }
            }
        }
    }

    fn close(&mut self, out: &mut Vec<u8>, sink: &mut impl Sink) {
        if !self.partial.is_empty() {
            let line = take(&mut self.partial);
            self.line(&line, out, sink);
        }
        self.after_cr = false;
        self.blocks.finish(&mut self.inline.refs);
    }

    pub fn finish(&mut self, out: &mut Vec<u8>) {
        self.finish_events(out, &mut ignore);
    }

    fn finish_events(&mut self, out: &mut Vec<u8>, sink: &mut impl Sink) {
        self.close(out, sink);
        self.pass = Pass::Indexed;
        self.drain(out, sink);
    }

    /// Back to the state of a new document with the same settings, keeping most buffers.
    pub fn reset(&mut self) {
        self.pass = Pass::Streaming;
        self.blocks.reset(self.inline.flavor);
        self.inline.reset();
        match &mut self.output {
            Output::Html(h) => h.reset(),
            Output::Ansi(a) => a.reset(),
            Output::Events => {}
        }
        self.pending = Pending::None;
        self.partial.clear();
        self.after_cr = false;
    }

    /// Starts collecting definitions without output.
    pub fn begin_index(&mut self) -> Bookmark {
        self.pass = Pass::Index;
        Bookmark {
            blocks: self.blocks.clone(),
            pending: self.pending,
            partial: self.partial.clone(),
            after_cr: self.after_cr,
        }
    }

    /// Ends indexing. The bytes fed since `point` must be fed again.
    pub fn rewind(&mut self, point: Bookmark) {
        self.close(&mut vec![], &mut ignore);
        self.blocks = point.blocks;
        self.pending = point.pending;
        self.partial = point.partial;
        self.after_cr = point.after_cr;
        self.pass = Pass::Indexed;
    }

    /// Definitions stored so far and heading slugs handed out, as map capacities.
    #[cfg(test)]
    pub fn map_capacities(&self) -> (usize, usize) {
        let slugs = match &self.output {
            Output::Html(h) => h.slug_capacity(),
            _ => 0,
        };
        (self.inline.refs.capacity(), slugs)
    }

    pub fn is_deferred(&self) -> bool {
        self.pass == Pass::Deferred
    }

    /// Bytes held back while waiting for definitions.
    pub fn deferred_bytes(&self) -> usize {
        if self.is_deferred() {
            self.blocks.held_bytes() + self.partial.len() + self.inline.refs.held_bytes()
        } else {
            0
        }
    }
}

/// Feeds the blocks of a document to a callback instead of rendering them, with the range of
/// input bytes each block and each piece of text came from.
pub struct EventStream {
    inner: Renderer,
    /// Offset of the next chunk in the input, and of the unterminated line.
    at: usize,
    partial_at: usize,
    /// The unterminated line ended with a CR that may still turn out to be half of a CRLF.
    pending_cr: bool,
}

/// Parser state at the start of a replayable byte range of an `EventStream`.
pub struct EventBookmark {
    inner: Bookmark,
    at: usize,
    partial_at: usize,
    pending_cr: bool,
}

impl EventStream {
    pub fn new(flavor: Flavor) -> Self {
        let mut inner = Renderer::new(Output::Events, flavor);
        inner.blocks.origin = Some(Box::default());
        EventStream {
            inner,
            at: 0,
            partial_at: 0,
            pending_cr: false,
        }
    }

    fn set_line(&mut self, start: usize, end: usize, next: usize) {
        if let Some(o) = &mut self.inner.blocks.origin {
            o.line = start..end;
            o.line_next = next;
        }
    }

    /// Parses the unterminated line plus `rest`, which ends at the input offset `end`.
    fn end_partial(&mut self, rest: &[u8], end: usize, next: usize, sink: &mut impl Sink) {
        self.set_line(self.partial_at, end, next);
        let mut line = take(&mut self.inner.partial);
        line.extend_from_slice(rest);
        self.inner.parse(&line, &mut vec![], sink);
        line.clear();
        self.inner.partial = line;
    }

    /// Appends a UTF-8 chunk, split anywhere. A CR at its end waits for the next byte, so that
    /// the ranges do not depend on the split.
    pub fn feed(&mut self, chunk: &[u8], sink: &mut impl Sink) {
        if chunk.is_empty() {
            return;
        }
        let base = self.at;
        self.at += chunk.len();
        let mut i = 0;
        if take(&mut self.pending_cr) {
            i = usize::from(chunk[0] == b'\n');
            let end = self.partial_at + self.inner.partial.len();
            self.end_partial(b"", end, base + i, sink);
        }
        while i < chunk.len() {
            let hit = memchr::memchr2(b'\n', b'\r', &chunk[i..]).map_or(chunk.len(), |k| i + k);
            let mut next = hit + 1;
            let cr = chunk.get(hit) == Some(&b'\r');
            if hit == chunk.len() || (cr && next == chunk.len()) {
                if self.inner.partial.is_empty() {
                    self.partial_at = base + i;
                }
                self.inner.partial.extend_from_slice(&chunk[i..hit]);
                self.pending_cr = cr;
                return;
            }
            next += usize::from(cr && chunk[next] == b'\n');
            if self.inner.partial.is_empty() {
                self.set_line(base + i, base + hit, base + next);
                self.inner.parse(&chunk[i..hit], &mut vec![], sink);
            } else {
                self.end_partial(&chunk[i..hit], base + hit, base + next, sink);
            }
            i = next;
        }
    }

    fn close(&mut self, sink: &mut impl Sink) {
        let cr = take(&mut self.pending_cr);
        if cr || !self.inner.partial.is_empty() {
            let end = self.partial_at + self.inner.partial.len();
            self.end_partial(b"", end, end + usize::from(cr), sink);
        }
    }

    /// Flushes the last line, the open containers and everything held back.
    pub fn finish(&mut self, sink: &mut impl Sink) {
        self.close(sink);
        self.inner.finish_events(&mut vec![], sink);
    }

    /// Back to the state of a new document, keeping buffers.
    pub fn reset(&mut self) {
        self.inner.reset();
        self.at = 0;
        self.partial_at = 0;
        self.pending_cr = false;
    }

    pub fn deferred_bytes(&self) -> usize {
        if !self.inner.is_deferred() {
            return 0;
        }
        self.inner.deferred_bytes() + usize::from(self.pending_cr)
    }

    /// Starts collecting definitions without calling the sink.
    pub fn begin_index(&mut self) -> EventBookmark {
        EventBookmark {
            inner: self.inner.begin_index(),
            at: self.at,
            partial_at: self.partial_at,
            pending_cr: self.pending_cr,
        }
    }

    /// Ends indexing. The bytes fed since `point` must be fed again.
    pub fn rewind(&mut self, point: EventBookmark) {
        self.close(&mut ignore);
        self.inner.rewind(point.inner);
        self.at = point.at;
        self.partial_at = point.partial_at;
        self.pending_cr = point.pending_cr;
    }
}

#[cfg(test)]
pub mod testing {
    //! Private helpers for the translated tests.
    use super::{Lines, Next, Renderer};

    pub fn fence_lines(
        r: &mut Renderer,
        chunk: &[u8],
        start: usize,
        hit: usize,
        ch: u8,
        limit: usize,
    ) -> (usize, Option<usize>) {
        let mut lines = Lines::new(hit + 1);
        let end = r.fence_lines(chunk, start, hit, ch, limit, &mut lines);
        match lines.next(chunk) {
            Next::Line(hit) => (end, Some(hit)),
            _ => (end, None),
        }
    }
}
