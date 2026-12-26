//! Streaming driver: splits input into lines, feeds the block scanner and emits finished
//! top-level blocks. A block that may use a later reference definition waits for the end of the
//! input, unless the caller can index the definitions first and then replay the bytes.
use crate::Flavor;
use crate::ansi::Ansi;
use crate::blocks::{Block, Blocks, atx_open, plain_line_start};
use crate::bytes::*;
use crate::ctl::{self, Pending};
use crate::html::{Html, Options};
use crate::inline::Inline;
use crate::reference::inline_target_spans;
use std::mem::take;

enum Output {
    Html(Html),
    Ansi(Ansi),
}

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
}

/// Parser state at the start of a replayable byte range.
pub struct Bookmark {
    blocks: Blocks,
    pending: Pending,
    partial: Vec<u8>,
    after_cr: bool,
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
        }
    }

    pub fn html(opts: Options) -> Self {
        Self::new(Output::Html(Html::new(opts)), opts.flavor)
    }

    pub fn ansi(width: usize, flavor: Flavor) -> Self {
        Self::new(Output::Ansi(Ansi::new(width)), flavor)
    }

    fn drain(&mut self, out: &mut Vec<u8>) {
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
            }
        }
        self.blocks.clear_events();
    }

    fn line(&mut self, s: &[u8], out: &mut Vec<u8>) {
        // Controls go before Markdown can split them at a delimiter.
        if let Output::Ansi(_) = self.output
            && (self.pending != Pending::None || ctl::find_control(s, 0) < s.len())
        {
            let mut clean = take(&mut self.clean);
            clean.clear();
            ctl::strip_into(s, &mut self.pending, &mut clean);
            self.parse(&clean, out);
            self.clean = clean;
        } else {
            self.parse(s, out);
        }
    }

    fn parse(&mut self, s: &[u8], out: &mut Vec<u8>) {
        if self.blocks.quick_line(s, self.pass == Pass::Index) {
            return;
        }
        if let Some(root) = self.blocks.scan_line(s, &mut self.inline.refs) {
            self.drain(out);
            self.blocks.begin_root(s, root);
        }
        if self.blocks.at_root() {
            self.drain(out);
        }
    }

    /// Handles a whole top-level paragraph or heading at `chunk[at..]` without queueing it.
    /// Returns the offset after the consumed lines, or `None` if the line scanner must run.
    fn direct(&mut self, chunk: &[u8], at: usize, out: &mut Vec<u8>) -> Option<usize> {
        if !self.blocks.is_fresh() || self.pass == Pass::Deferred || self.pending != Pending::None {
            return None;
        }
        let first = *chunk.get(at)?;
        if first == b'\n' {
            self.blocks.note_blank();
            return Some(at + 1);
        }
        let ansi = matches!(self.output, Output::Ansi(_));
        if first == b'#' && !ansi {
            let end = at + memchr::memchr2(b'\n', b'\r', &chunk[at..])?;
            let line = &chunk[at..end];
            let (level, st, en) = atx_open(line, 0).filter(|_| chunk[end] == b'\n')?;
            let text = &line[st..en];
            if self.pass == Pass::Streaming && may_need_definition(text) {
                return None;
            }
            if self.pass != Pass::Index
                && let Output::Html(h) = &mut self.output
            {
                h.heading(out, level, text, &mut self.inline);
            }
            self.blocks.note_blank();
            return Some(end + 1);
        }
        if !plain_line_start(first) || first == b'[' {
            return None;
        }
        // Collect plain lines up to a blank one.
        let mut last = at;
        let mut end = at;
        let blank = loop {
            let Some(k) = memchr::memchr2(b'\n', b'\r', &chunk[last..]) else {
                break false;
            };
            if chunk[last + k] == b'\r' {
                break false;
            }
            end = last + k + 1;
            match chunk.get(end) {
                Some(b'\n') => break true,
                Some(b) if plain_line_start(*b) && *b != b'\r' => last = end,
                _ => break false,
            }
        };
        if end == at || (ansi && ctl::find_control(&chunk[..end], at) < end) {
            return None;
        }
        let mut en = end;
        while en > at && is_space(chunk[en - 1]) {
            en -= 1;
        }
        let para = &chunk[at..en];
        if !blank || (self.pass == Pass::Streaming && may_need_definition(para)) {
            // Lines that end the chunk or precede another construct stay an open paragraph.
            if last == end {
                last = at + memchr::memrchr(b'\n', &chunk[at..end - 1]).map_or(0, |k| k + 1);
            }
            self.blocks.open_para(&chunk[at..end], last - at);
            return Some(end);
        }
        self.blocks.note_blank();
        if !para.is_empty() && self.pass != Pass::Index {
            match &mut self.output {
                Output::Html(h) => h.paragraph(out, para, &mut self.inline),
                Output::Ansi(a) => a.paragraph(out, para, &mut self.inline),
            }
        }
        Some(end + 1)
    }

    /// Appends validated input. CR, LF and CRLF each end a line, even across chunks.
    pub fn feed(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
        if chunk.is_empty() {
            return;
        }
        let mut i = usize::from(take(&mut self.after_cr) && chunk[0] == b'\n');
        while i < chunk.len() {
            if self.partial.is_empty()
                && let Some(next) = self.direct(chunk, i, out)
            {
                i = next;
                continue;
            }
            let Some(k) = memchr::memchr2(b'\n', b'\r', &chunk[i..]) else {
                self.partial.extend_from_slice(&chunk[i..]);
                return;
            };
            let hit = i + k;
            if self.partial.is_empty() {
                self.line(&chunk[i..hit], out);
            } else {
                let mut line = take(&mut self.partial);
                line.extend_from_slice(&chunk[i..hit]);
                self.line(&line, out);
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

    fn close(&mut self, out: &mut Vec<u8>) {
        if !self.partial.is_empty() {
            let line = take(&mut self.partial);
            self.line(&line, out);
        }
        self.after_cr = false;
        self.blocks.finish(&mut self.inline.refs);
    }

    pub fn finish(&mut self, out: &mut Vec<u8>) {
        self.close(out);
        self.pass = Pass::Indexed;
        self.drain(out);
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
        self.close(&mut vec![]);
        self.blocks = point.blocks;
        self.pending = point.pending;
        self.partial = point.partial;
        self.after_cr = point.after_cr;
        self.pass = Pass::Indexed;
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
