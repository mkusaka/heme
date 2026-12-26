//! Terminal output: SGR styles, grapheme-aware wrapping, nested quote and list prefixes, and
//! column-fitted tables.
use crate::Flavor;
use crate::autolink::Auto;
use crate::blocks::*;
use crate::bytes::*;
use crate::ctl::sequence_end;
use crate::inline::*;
use crate::unicode::{Cluster, cluster_at};

/// Nesting never narrows the text below this many columns.
const MIN_NEST_WIDTH: usize = 20;
/// Prefixes deeper than this are not drawn, so lazy lines cannot expand by the nesting depth.
const PREFIX_LIMIT: usize = 32;
const RULE_WIDTH: usize = 60;

const BOLD: &[u8] = b"\x1b[1m";
const DIM: &[u8] = b"\x1b[2m";
const NORMAL: &[u8] = b"\x1b[22m";
const UNDERLINE: &[u8] = b"\x1b[4m";
const NO_UNDERLINE: &[u8] = b"\x1b[24m";
const RESET: &[u8] = b"\x1b[0m";

fn nest_width(width: usize, step: usize) -> usize {
    if width <= MIN_NEST_WIDTH {
        width
    } else {
        (width - step).max(MIN_NEST_WIDTH)
    }
}

/// Nesting depth of each attribute, so that inner spans never clear an outer one.
#[derive(Clone, Copy, Default)]
struct Style {
    bold: usize,
    italic: usize,
    underline: usize,
    strike: usize,
}

fn enter(out: &mut Vec<u8>, depth: &mut usize, seq: &[u8]) {
    if *depth == 0 {
        out.extend_from_slice(seq);
    }
    *depth += 1;
}

fn leave(out: &mut Vec<u8>, depth: &mut usize, seq: &[u8]) {
    if *depth == 0 {
        return;
    }
    *depth -= 1;
    if *depth == 0 {
        out.extend_from_slice(seq);
    }
}

impl Style {
    fn open(&mut self, out: &mut Vec<u8>, tag: Tag) {
        match tag {
            Tag::Em => enter(out, &mut self.italic, b"\x1b[3m"),
            Tag::Strong => enter(out, &mut self.bold, BOLD),
            Tag::Del => enter(out, &mut self.strike, b"\x1b[9m"),
        }
    }

    fn close(&mut self, out: &mut Vec<u8>, tag: Tag) {
        match tag {
            Tag::Em => leave(out, &mut self.italic, b"\x1b[23m"),
            Tag::Strong => leave(out, &mut self.bold, NORMAL),
            Tag::Del => leave(out, &mut self.strike, b"\x1b[29m"),
        }
    }

    /// SGR 22 also clears bold, so an enclosing bold span is turned on again.
    fn leave_dim(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(NORMAL);
        if self.bold > 0 {
            out.extend_from_slice(BOLD);
        }
    }
}

/// Appends `s` without escape sequences, control characters other than tab, line separators and
/// bidi controls, so a document cannot drive the terminal or spoof text order.
fn push_clean(out: &mut Vec<u8>, s: &[u8]) {
    let (mut seg, mut i) = (0, 0);
    loop {
        i = find_unclean(s, i);
        let Some(b) = s.get(i) else { break };
        let end = match (b, s.get(i + 1), s.get(i + 2)) {
            (0x1b | 0xc2, ..) if sequence_end(s, i) > i => sequence_end(s, i),
            (0xd8, Some(0x9c), _) => i + 2,
            (0xe2, Some(0x80), Some(0x8e | 0x8f | 0xa8..=0xae))
            | (0xe2, Some(0x81), Some(0xa6..=0xa9)) => i + 3,
            (0..32 | 127, ..) => i + 1,
            _ => {
                i += 1;
                continue;
            }
        };
        out.extend_from_slice(&s[seg..i]);
        seg = end;
        i = end;
    }
    out.extend_from_slice(&s[seg..]);
}

/// Next run of printable ASCII from `low` up, or one grapheme cluster. The last character of a
/// run stays back when a non-ASCII scalar follows, because the two could form one cluster.
fn advance(s: &[u8], at: usize, low: u8) -> Cluster {
    if (low..127).contains(&s[at]) {
        let mut end = ascii_end(s, at, low);
        if s.get(end).is_some_and(|b| *b >= 128) {
            end -= 1;
        }
        if end > at {
            return Cluster {
                end,
                width: end - at,
            };
        }
    }
    cluster_at(s, at)
}

fn width_of(s: &[u8]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        let end = sequence_end(s, i);
        if end > i {
            i = end;
            continue;
        }
        let c = advance(s, i, 32);
        n += c.width;
        i = c.end;
    }
    n
}

/// (byte length, width) of the longest prefix within `width` columns.
fn fit_prefix(s: &[u8], width: usize) -> (usize, usize) {
    let (mut n, mut i) = (0, 0);
    while i < s.len() {
        let end = sequence_end(s, i);
        if end > i {
            i = end;
            continue;
        }
        let c = cluster_at(s, i);
        if n + c.width > width {
            break;
        }
        n += c.width;
        i = c.end;
    }
    (i, n)
}

/// Copies styled text, breaking at the last space before a word would pass `width`.
fn wrap_into(out: &mut Vec<u8>, s: &[u8], width: usize) {
    let (mut seg, mut col, mut i) = (0, 0usize, 0);
    // Offset and column of the last space that can become a line break.
    let mut space: Option<(usize, usize)> = None;
    while i < s.len() {
        match s[i] {
            b' ' => {
                space = Some((i, col));
                col += 1;
                i += 1;
                continue;
            }
            b'\n' => {
                col = 0;
                space = None;
                i += 1;
                continue;
            }
            0x1b | 0xc2 => {
                let end = sequence_end(s, i);
                if end > i {
                    i = end;
                    continue;
                }
            }
            _ => {}
        }
        let c = advance(s, i, 33);
        if c.width > 0
            && col.saturating_add(c.width) > width
            && let Some((at, before)) = space
            && before > 0
        {
            out.extend_from_slice(&s[seg..at]);
            out.push(b'\n');
            seg = at + 1;
            col -= before + 1;
            space = None;
        }
        col += c.width;
        i = c.end;
    }
    out.extend_from_slice(&s[seg..]);
}

fn code_text(out: &mut Vec<u8>, raw: &[u8]) {
    for (i, line) in code_span(raw).split(|b| *b == b'\n').enumerate() {
        if i > 0 {
            out.push(b' ');
        }
        push_clean(out, line);
    }
}

fn alt_token(out: &mut Vec<u8>, s: &[u8], inl: &Inline, tok: Tok) {
    match tok {
        Tok::Text(a, b) | Tok::Auto(Auto { st: a, en: b, .. }) => push_clean(out, &s[a..b]),
        Tok::TextPool(a, b) | Tok::AutoPool(a, b) => push_clean(out, &inl.pool[a..b]),
        Tok::Code(a, b) => code_text(out, &s[a..b]),
        Tok::Html(..) | Tok::Open(_) | Tok::Close(_) => {}
        Tok::Break { .. } => out.push(b'\n'),
        Tok::Delim(slot) => {
            let d = &inl.delims[slot];
            out.resize(out.len() + d.literal, d.ch);
        }
    }
}

fn inline(out: &mut Vec<u8>, s: &[u8], inl: &mut Inline, outer: Style) {
    if !inl.parse(s) {
        return push_clean(out, s);
    }
    let mut style = outer;
    // Where the text of the open link starts in `out`.
    let mut anchor = None;
    let mut toks = inl.toks.iter().copied();
    while let Some(tok) = toks.next() {
        match tok {
            Tok::Text(a, b) | Tok::Html(a, b) => push_clean(out, &s[a..b]),
            Tok::TextPool(a, b) => push_clean(out, &inl.pool[a..b]),
            Tok::Code(a, b) => {
                out.extend_from_slice(b"\x1b[36m");
                code_text(out, &s[a..b]);
                out.extend_from_slice(b"\x1b[39m");
            }
            Tok::Auto(_) | Tok::AutoPool(..) => {
                let url = match tok {
                    Tok::AutoPool(a, b) => &inl.pool[a..b],
                    Tok::Auto(a) => &s[a.st..a.en],
                    _ => &[],
                };
                enter(out, &mut style.underline, UNDERLINE);
                push_clean(out, url);
                leave(out, &mut style.underline, NO_UNDERLINE);
            }
            Tok::Open(slot) if inl.links[slot].image => {
                out.extend_from_slice(b"\x1b[2m[image: ");
                for t in toks.by_ref() {
                    if matches!(t, Tok::Close(id) if id == slot) {
                        out.push(b']');
                        style.leave_dim(out);
                        break;
                    }
                    alt_token(out, s, inl, t);
                }
            }
            Tok::Open(slot) => {
                if inl.links[slot].target.safe {
                    enter(out, &mut style.underline, UNDERLINE);
                    anchor = Some(out.len());
                }
            }
            Tok::Close(slot) => {
                let Some(start) = anchor.take() else { continue };
                let mut url = vec![];
                push_clean(&mut url, inl.dest(s, &inl.links[slot].target));
                // A link whose text already is its URL does not repeat it.
                let show = !url.is_empty() && url[0] != b'#' && out[start..] != url[..];
                leave(out, &mut style.underline, NO_UNDERLINE);
                if show {
                    out.push(b' ');
                    out.extend_from_slice(DIM);
                    out.extend_from_slice(&url);
                    style.leave_dim(out);
                }
            }
            Tok::Break { .. } => out.push(b'\n'),
            Tok::Delim(slot) => {
                let d = &inl.delims[slot];
                for tag in inl.closes(d) {
                    style.close(out, tag);
                }
                out.resize(out.len() + d.literal, d.ch);
                for tag in inl.opens(d) {
                    style.open(out, tag);
                }
            }
        }
    }
}

/// Whether bold and dim are on, as far as the text written so far says.
#[derive(Clone, Copy, Default)]
struct Intensity {
    bold: bool,
    dim: bool,
}

impl Intensity {
    fn scan(&mut self, s: &[u8]) {
        let mut i = 0;
        while let Some(k) = memchr::memchr(0x1b, &s[i..]) {
            i += k + 1;
            if s.get(i) != Some(&b'[') {
                continue;
            }
            i += 1;
            let mut code = 0usize;
            while let Some(c) = s.get(i) {
                i += 1;
                match c {
                    b'0'..=b'9' => code = code.wrapping_mul(10).wrapping_add(usize::from(c - b'0')),
                    b';' | b'm' => {
                        match code {
                            0 | 22 => *self = Intensity::default(),
                            1 => self.bold = true,
                            2 => self.dim = true,
                            _ => {}
                        }
                        code = 0;
                        if *c == b'm' {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        }
    }

    fn restore(self, out: &mut Vec<u8>) {
        if self.bold {
            out.extend_from_slice(BOLD);
        }
        if self.dim {
            out.extend_from_slice(DIM);
        }
    }
}

/// A line prefix. Consecutive quote bars share one dim span.
#[derive(Default)]
struct Prefix {
    bytes: Vec<u8>,
    ends_dim: bool,
}

impl Prefix {
    fn push_bar(&mut self) {
        if self.ends_dim {
            self.bytes.truncate(self.bytes.len() - NORMAL.len());
        } else {
            self.bytes.extend_from_slice(DIM);
            self.ends_dim = true;
        }
        self.bytes.extend_from_slice("│ ".as_bytes());
        self.bytes.extend_from_slice(NORMAL);
    }

    fn pop_bar(&mut self, len: usize, ends_dim: bool) {
        if ends_dim {
            self.bytes.truncate(len - NORMAL.len());
            self.bytes.extend_from_slice(NORMAL);
        } else {
            self.bytes.truncate(len);
        }
        self.ends_dim = ends_dim;
    }
}

struct Context {
    /// Prefix of the next line only, valid while `at_first`.
    lead: Prefix,
    cont: Prefix,
    at_first: bool,
    in_list: bool,
    quote_bars: usize,
}

/// State to restore when a container closes.
struct Saved {
    width: usize,
    first: bool,
    in_list: bool,
    lead: (usize, bool),
    cont: (usize, bool),
}

impl Context {
    fn has_prefix(&self) -> bool {
        (self.at_first && !self.lead.bytes.is_empty()) || !self.cont.bytes.is_empty()
    }

    fn write_prefix(&mut self, out: &mut Vec<u8>) {
        if self.at_first {
            out.append(&mut self.lead.bytes);
            self.lead.ends_dim = false;
            self.at_first = false;
        } else {
            out.extend_from_slice(&self.cont.bytes);
        }
    }

    fn begin_item(&mut self, kind: List, task: Task) {
        if !self.at_first {
            self.lead.bytes.clear();
            self.lead.bytes.extend_from_slice(&self.cont.bytes);
        }
        let marker = match kind {
            List::Bullet => "\x1b[2m• \x1b[22m".to_owned(),
            List::Ordered(n) => format!("\x1b[2m{n}.\x1b[22m "),
        };
        self.lead.bytes.extend_from_slice(marker.as_bytes());
        self.lead.bytes.extend_from_slice(match task {
            Task::Checked => b"[x] ",
            Task::Unchecked => b"[ ] ",
            Task::None => b"",
        });
        self.cont.bytes.extend_from_slice(b"  ");
        self.lead.ends_dim = false;
        self.cont.ends_dim = false;
        self.at_first = true;
        self.in_list = true;
    }

    /// Writes wrapped lines between `open` and `close`, each behind its prefix. A quote bar ends
    /// with SGR 22, so bold and dim are restored after it.
    fn write_lines(&mut self, out: &mut Vec<u8>, s: &[u8], open: &[u8], close: &[u8]) {
        if !self.has_prefix() {
            out.extend_from_slice(open);
            out.extend_from_slice(s);
            out.extend_from_slice(close);
            out.push(b'\n');
            self.at_first = false;
            return;
        }
        let mut intensity = Intensity::default();
        let mut at = 0;
        loop {
            let first = at == 0;
            let nl = find(s, at, s.len(), b'\n');
            let last = nl == s.len();
            let head: &[u8] = if first { open } else { b"" };
            let tail: &[u8] = if last { close } else { b"" };
            let line = &s[at..nl];
            if !(head.is_empty() && line.is_empty() && tail.is_empty()) {
                self.write_prefix(out);
                if !first && !line.is_empty() && self.quote_bars > 0 {
                    intensity.restore(out);
                }
                for part in [head, line] {
                    out.extend_from_slice(part);
                    if self.quote_bars > 0 && !last {
                        intensity.scan(part);
                    }
                }
                out.extend_from_slice(tail);
                out.push(b'\n');
            } else if !last {
                if self.at_first && self.in_list {
                    self.write_prefix(out);
                }
                out.push(b'\n');
            } else if !self.in_list {
                out.push(b'\n');
            }
            if last {
                return;
            }
            at = nl + 1;
        }
    }
}

/// Shrinks columns to a common cap (at least 3) until they fit `limit`, handing out what is left
/// one column each from the left.
fn shrink(widths: &mut [usize], limit: usize) {
    let capped = |widths: &[usize], cap: usize| widths.iter().map(|w| (*w).min(cap)).sum::<usize>();
    let mut hi = widths.iter().copied().max().unwrap_or(0);
    let mut lo = 3;
    let mut rem = 0;
    if hi <= lo {
        return;
    }
    if capped(widths, lo) < limit {
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if capped(widths, mid) <= limit {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        rem = limit - capped(widths, lo);
    }
    for w in widths.iter_mut().filter(|w| **w > lo) {
        let extra = rem.min(1);
        *w = lo + extra;
        rem -= extra;
    }
}

fn dashes(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice("─".repeat(n).as_bytes());
}

/// A rendered table cell in the table's pool.
#[derive(Clone)]
struct Cell {
    text: Span,
    width: usize,
}

pub struct Ansi {
    width: usize,
    /// No block was written yet, so no blank line goes before the next one.
    first: bool,
    styled: Vec<u8>,
    wrapped: Vec<u8>,
}

impl Ansi {
    pub fn new(width: usize) -> Self {
        Ansi {
            width,
            first: true,
            styled: vec![],
            wrapped: vec![],
        }
    }

    fn write_text(
        &mut self,
        out: &mut Vec<u8>,
        s: &[u8],
        width: usize,
        sgr: (&[u8], &[u8], Style),
        ctx: &mut Context,
        inl: &mut Inline,
    ) {
        self.styled.clear();
        inline(&mut self.styled, s, inl, sgr.2);
        let mut text = &self.styled;
        if text.len() > width {
            self.wrapped.clear();
            wrap_into(&mut self.wrapped, text, width);
            text = &self.wrapped;
        }
        ctx.write_lines(out, text, sgr.0, sgr.1);
    }

    /// Writes a top-level paragraph outside of any batch.
    pub fn paragraph(&mut self, out: &mut Vec<u8>, s: &[u8], inl: &mut Inline) {
        if !std::mem::take(&mut self.first) {
            out.push(b'\n');
        }
        self.styled.clear();
        inline(&mut self.styled, s, inl, Style::default());
        if self.styled.len() > self.width {
            wrap_into(out, &self.styled, self.width);
        } else {
            out.extend_from_slice(&self.styled);
        }
        out.push(b'\n');
    }

    fn leaf(
        &mut self,
        out: &mut Vec<u8>,
        event: &Block,
        b: &Blocks,
        width: usize,
        ctx: &mut Context,
        inl: &mut Inline,
    ) {
        let s = &b.text[..];
        match event {
            Block::Heading { level, text } => {
                let underline = usize::from(*level <= 2);
                let open: &[u8] = if *level <= 2 { b"\x1b[1m\x1b[4m" } else { BOLD };
                let style = Style {
                    bold: 1,
                    underline,
                    ..Style::default()
                };
                let sgr = (open, RESET, style);
                self.write_text(out, &s[text.clone()], width, sgr, ctx, inl);
            }
            Block::Para { text, .. } => {
                let sgr = (&b""[..], &b""[..], Style::default());
                self.write_text(out, &s[text.clone()], width, sgr, ctx, inl);
            }
            Block::Rule => {
                ctx.write_prefix(out);
                out.extend_from_slice(DIM);
                dashes(out, width.min(RULE_WIDTH));
                out.extend_from_slice(NORMAL);
                out.push(b'\n');
            }
            Block::Code { text, .. } | Block::Raw(text) => code_block(out, &s[text.clone()], ctx),
            Block::Table {
                text,
                columns,
                body,
            } => {
                let heads = &b.columns[columns.clone()];
                table(out, &s[text.clone()], *body, heads, width, ctx, inl);
            }
            _ => {}
        }
    }

    pub fn blocks(&mut self, out: &mut Vec<u8>, b: &Blocks, inl: &mut Inline) {
        let mut ctx = Context {
            lead: Prefix::default(),
            cont: Prefix::default(),
            at_first: true,
            in_list: false,
            quote_bars: 0,
        };
        let mut stack: Vec<Saved> = vec![];
        let mut width = self.width;
        for event in &b.events {
            let times = match event {
                Block::Quote(n) | Block::EndQuote(n) => *n,
                Block::EndList { count, .. } => *count,
                _ => 1,
            };
            for _ in 0..times {
                if let Block::EndQuote(_) | Block::EndItem | Block::EndList { .. } = event {
                    let Some(saved) = stack.pop() else { continue };
                    if stack.len() < PREFIX_LIMIT {
                        if let Block::EndQuote(_) = event {
                            if ctx.at_first {
                                ctx.lead.pop_bar(saved.lead.0, saved.lead.1);
                            }
                            ctx.cont.pop_bar(saved.cont.0, saved.cont.1);
                            ctx.quote_bars -= 1;
                        } else {
                            // An item without content still shows its marker.
                            if ctx.at_first {
                                ctx.write_prefix(out);
                                out.push(b'\n');
                            }
                            ctx.cont.bytes.truncate(saved.cont.0);
                            ctx.cont.ends_dim = saved.cont.1;
                        }
                    }
                    ctx.in_list = saved.in_list;
                    self.first = saved.first;
                    width = saved.width;
                    continue;
                }
                let next_item = matches!(
                    event,
                    Block::Item {
                        position: Position::Next,
                        ..
                    }
                );
                if !next_item {
                    if !self.first && !ctx.in_list {
                        out.push(b'\n');
                    }
                    self.first = false;
                }
                if !matches!(event, Block::Quote(_) | Block::Item { .. }) {
                    self.leaf(out, event, b, width, &mut ctx, inl);
                    continue;
                }
                stack.push(Saved {
                    width,
                    first: self.first,
                    in_list: ctx.in_list,
                    lead: (ctx.lead.bytes.len(), ctx.lead.ends_dim),
                    cont: (ctx.cont.bytes.len(), ctx.cont.ends_dim),
                });
                self.first = true;
                if stack.len() > PREFIX_LIMIT {
                    continue;
                }
                if let Block::Item { kind, task, .. } = event {
                    ctx.begin_item(*kind, *task);
                    width = nest_width(width, 2);
                } else {
                    if ctx.at_first {
                        ctx.lead.push_bar();
                    }
                    ctx.cont.push_bar();
                    ctx.quote_bars += 1;
                    width = nest_width(width, 4);
                }
            }
        }
    }
}

fn code_block(out: &mut Vec<u8>, text: &[u8], ctx: &mut Context) {
    let prefix = ctx.has_prefix();
    if !prefix {
        out.extend_from_slice(DIM);
        ctx.at_first = false;
    }
    for line in text.split_inclusive(|b| *b == b'\n') {
        if prefix {
            ctx.write_prefix(out);
            out.extend_from_slice(DIM);
        }
        out.extend_from_slice(b"  ");
        push_clean(out, line.strip_suffix(b"\n").unwrap_or(line));
        if prefix {
            out.extend_from_slice(NORMAL);
        }
        out.push(b'\n');
    }
    if !prefix {
        out.extend_from_slice(NORMAL);
    }
}

/// Renders one cell on a single line into `pool`.
fn render_cell(pool: &mut Vec<u8>, raw: &[u8], inl: &mut Inline, outer: Style) -> Cell {
    let start = pool.len();
    if is_plain_ansi(raw, inl.flavor == Flavor::Gfm) {
        pool.extend_from_slice(raw);
        return Cell {
            text: start..pool.len(),
            width: raw.len(),
        };
    }
    if memchr::memchr(b'\\', raw).is_some() {
        let mut cell = Vec::with_capacity(raw.len());
        unescape_pipes(raw, &mut cell);
        inline(pool, &cell, inl, outer);
    } else {
        inline(pool, raw, inl, outer);
    }
    for b in &mut pool[start..] {
        if matches!(b, b'\n' | b'\t') {
            *b = b' ';
        }
    }
    let width = width_of(&pool[start..]);
    Cell {
        text: start..pool.len(),
        width,
    }
}

fn pad_cell(out: &mut Vec<u8>, pool: &[u8], cell: &Cell, width: usize, align: Align) {
    let text = &pool[cell.text.clone()];
    let cut = cell.width > width;
    let (end, used) = if cut {
        fit_prefix(text, width)
    } else {
        (text.len(), cell.width)
    };
    let pad = width - used;
    let left = match align {
        Align::Right => pad,
        Align::Center => pad / 2,
        Align::Left | Align::None => 0,
    };
    out.resize(out.len() + left, b' ');
    out.extend_from_slice(&text[..end]);
    if cut {
        out.extend_from_slice(RESET);
    }
    out.resize(out.len() + pad - left, b' ');
}

fn table(
    out: &mut Vec<u8>,
    s: &[u8],
    body: usize,
    heads: &[Column],
    width: usize,
    ctx: &mut Context,
    inl: &mut Inline,
) {
    let mut pool = vec![];
    let bold = Style {
        bold: 1,
        ..Style::default()
    };
    let head_cells: Vec<Cell> = heads
        .iter()
        .map(|h| render_cell(&mut pool, &s[h.cell.clone()], inl, bold))
        .collect();
    let mut widths: Vec<usize> = head_cells.iter().map(|c| c.width).collect();
    let mut cells: Vec<Cell> = vec![];
    // (cells present, columns written) of each row.
    let mut rows = vec![];
    let mut row = vec![];
    let mut padded = 0;
    let mut at = body;
    while at < s.len() {
        let end = find(s, at, s.len(), b'\n');
        let line = &s[at..end];
        at = end + 1;
        split_row(line, &mut row);
        row.truncate(heads.len());
        for (span, w) in row.iter().zip(&mut widths) {
            let cell = render_cell(&mut pool, &line[span.clone()], inl, Style::default());
            *w = cell.width.max(*w);
            cells.push(cell);
        }
        rows.push((
            row.len(),
            row_width(heads.len(), row.len(), at, &mut padded),
        ));
    }
    let gap = (heads.len() - 1) * 3;
    if widths.iter().sum::<usize>() + gap > width {
        shrink(&mut widths, width.saturating_sub(gap));
    }
    ctx.write_prefix(out);
    for (k, cell) in head_cells.iter().enumerate() {
        if k > 0 {
            out.extend_from_slice(" │ ".as_bytes());
        }
        out.extend_from_slice(BOLD);
        pad_cell(out, &pool, cell, widths[k], heads[k].align);
        out.extend_from_slice(NORMAL);
    }
    out.push(b'\n');
    ctx.write_prefix(out);
    for (k, w) in widths.iter().enumerate() {
        if k > 0 {
            out.extend_from_slice("─┼─".as_bytes());
        }
        dashes(out, *w);
    }
    out.push(b'\n');
    let empty = Cell {
        text: 0..0,
        width: 0,
    };
    let mut cells = cells.iter();
    for (present, cols) in rows {
        let row = cells.as_slice();
        ctx.write_prefix(out);
        for k in 0..cols {
            if k > 0 {
                out.extend_from_slice(" │ ".as_bytes());
            }
            let cell = if k < present { &row[k] } else { &empty };
            pad_cell(out, &pool, cell, widths[k], heads[k].align);
        }
        out.push(b'\n');
        cells = row[present..].iter();
    }
}
