//! `-U` searches: the whole input is one haystack, and matches are grouped into blocks of whole
//! lines for printing.
use crate::cli::Mode;
use crate::decode::Decoder;
use crate::engine::{self, LineMatch, NL, Span, count_byte, line_begin};
use crate::output::{Hit, Printer, visible_len};
use crate::search::{
    BLOCK, Carry, Env, Origin, Search, Shape, back_lines, count_lines, scan_tail, skip_lines,
};
use crate::sink::{Fail, Res, Sink};
use memchr::memchr;
use std::io::Read;
use std::time::Instant;

struct MSpan {
    start: usize,
    end: usize,
    /// End of the last line the match touches.
    block_end: usize,
    /// A match ending in `\n` where the pattern could also match nothing right after it: the next
    /// line stays selected.
    opens_next: bool,
}

struct Block {
    start: usize,
    end: usize,
    first_line: u64,
    line_count: u64,
    /// Relative to `start`.
    spans: Vec<Span>,
}

#[derive(Default)]
struct Blocks {
    list: Vec<Block>,
    lines: u64,
    matches: u64,
    /// A match past the budget was seen.
    cut_short: bool,
    hits: u64,
}

fn enclosing_end(data: &[u8], start: usize, end: usize) -> usize {
    if end > start && data[end - 1] == NL {
        return end;
    }
    memchr(NL, &data[end..]).map_or(data.len(), |k| end + k + 1)
}

fn collect(env: &Env, data: &[u8]) -> Res<Vec<MSpan>> {
    let mut out: Vec<MSpan> = vec![];
    if data.is_empty() {
        return Ok(out);
    }
    let trailing_nl = data[data.len() - 1] == NL;
    let out_cell = std::cell::RefCell::new(&mut out);
    env.e.each_span(
        data,
        |(start, end)| {
            if start == end && start == data.len() && trailing_nl {
                return;
            }
            out_cell.borrow_mut().push(MSpan {
                start,
                end,
                block_end: enclosing_end(data, start, end),
                opens_next: start < end
                    && end < data.len()
                    && data[end - 1] == NL
                    && env.e.matches_empty_at(data, end),
            });
        },
        |at| {
            if at > 0
                && at < data.len()
                && data[at - 1] == NL
                && let Some(s) = out_cell.borrow_mut().last_mut()
                && s.end == at
            {
                s.opens_next = true;
            }
        },
    )?;
    Ok(out)
}

fn group(data: &[u8], spans: &[MSpan], limit: Option<u64>) -> Blocks {
    let mut b = Blocks::default();
    let (mut line, mut counted) = (1, 0);
    let spent = |hits: u64| limit.is_some_and(|n| hits >= n);
    for s in spans {
        let last_end = b.list.last().map_or(0, |l| l.end);
        let extends = !b.list.is_empty() && s.start < last_end;
        if spent(b.hits) && !(extends && s.end <= last_end) {
            b.cut_short = true;
            break;
        }
        let eof_empty = s.start == s.end && s.start == data.len();
        let begin = line_begin(data, s.start);
        if extends || (!b.list.is_empty() && begin < last_end) {
            let l = b.list.last_mut().unwrap();
            if s.block_end > l.end {
                let added = count_lines(&data[l.end..s.block_end], NL);
                l.end = s.block_end;
                l.line_count += added;
                b.lines += added;
            }
            if !eof_empty && s.start < l.end {
                l.spans.push((s.start - l.start, s.end - l.start));
                b.matches += 1;
                b.hits += 1;
            }
        } else {
            line += count_byte(NL, &data[counted..begin]);
            counted = begin;
            let mut l = Block {
                start: begin,
                end: s.block_end,
                first_line: line,
                line_count: count_lines(&data[begin..s.block_end], NL),
                spans: vec![],
            };
            if !eof_empty && s.start < s.block_end {
                l.spans.push((s.start - begin, s.end - begin));
                b.matches += 1;
                b.hits += 1;
            } else if b.hits == 0 {
                b.hits = 1;
            }
            b.lines += l.line_count;
            b.list.push(l);
        }
        if s.opens_next
            && let Some(l) = b.list.last_mut()
        {
            if spent(b.hits) {
                b.cut_short = true;
                break;
            }
            let end = enclosing_end(data, s.end, s.end);
            if end > l.end {
                let added = count_lines(&data[l.end..end], NL);
                l.end = end;
                l.line_count += added;
                b.lines += added;
            }
            b.hits += 1;
        }
    }
    b
}

/// The spans of a block that touch the line `lo..hi`, relative to it.
fn clip(spans: &[Span], lo: usize, hi: usize, end_empty: bool) -> Vec<Span> {
    let mut out = vec![];
    for &(s, e) in spans {
        if e < lo {
            continue;
        }
        if s > hi {
            break;
        }
        if s == e {
            if s >= lo && (s < hi || (end_empty && s == hi)) {
                out.push((s - lo, e - lo));
            }
        } else if e > lo && s < hi {
            out.push((s.max(lo) - lo, e.min(hi) - lo));
        }
    }
    out
}

/// Splits `data[from..to]` into lines: offset and end of each.
fn lines(data: &[u8], from: usize, to: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut at = from;
    std::iter::from_fn(move || {
        if at >= to {
            return None;
        }
        let end = memchr(NL, &data[at..to]).map_or(to, |k| at + k + 1);
        Some((std::mem::replace(&mut at, end), end))
    })
}

struct Multi<'a> {
    env: Env<'a>,
    p: Printer<'a>,
    data: &'a [u8],
}

impl Multi<'_> {
    fn text_end(&self, start: usize, end: usize) -> usize {
        let e = if end > start && self.data[end - 1] == NL {
            end - 1
        } else {
            end
        };
        if self.env.o.crlf && e > start && self.data[e - 1] == b'\r' {
            e - 1
        } else {
            e
        }
    }

    /// One line of a block or of its context. A block with spans gets ripgrep's own terminator.
    #[allow(clippy::too_many_arguments)]
    fn physical(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        col: Option<usize>,
        at: usize,
        text: &[u8],
        spans: &[Span],
        hit: bool,
        has_spans: bool,
    ) {
        self.p.prefix(out, line, col, at as u64, hit);
        let own_term = self.env.o.crlf && hit && has_spans && self.env.wants_spans(false);
        let text = if own_term {
            &text[..self.p.body_len(text)]
        } else {
            text
        };
        self.p.body(out, text, spans, hit, None);
    }

    fn context(&self, out: &mut Vec<u8>, from: usize, to: usize, mut line: u64) {
        for (a, b) in lines(self.data, from, to) {
            let text = &self.data[a..b];
            if self.env.o.json {
                self.p
                    .json_line(out, line, a as u64, text, &[], false, false);
            } else {
                self.physical(out, line, None, a, text, &[], false, false);
            }
            line += 1;
        }
    }

    fn json_block(&self, out: &mut Vec<u8>, b: &Block) {
        let all: Vec<(usize, usize)> = lines(self.data, b.start, b.end).collect();
        let rel = |x: usize| x - b.start;
        let touched = |l: &(usize, usize)| !clip(&b.spans, rel(l.0), rel(l.1), false).is_empty();
        let (mut i, mut line) = (0, b.first_line);
        while i < all.len() {
            let mut j = i + 1;
            let hit = touched(&all[i]);
            while hit && j < all.len() && touched(&all[j]) {
                j += 1;
            }
            let (from, to) = (all[i].0, all[j - 1].1);
            let spans = if hit {
                clip(&b.spans, rel(from), rel(to), false)
            } else {
                vec![]
            };
            let text = &self.data[from..to];
            self.p
                .json_line(out, line, from as u64, text, &spans, true, hit);
            line += (j - i) as u64;
            i = j;
        }
    }

    fn whole_lines(&self, out: &mut Vec<u8>, b: &Block) {
        for (k, (s, e)) in lines(self.data, b.start, b.end).enumerate() {
            let line = b.first_line + k as u64;
            self.physical(out, line, None, s, &self.data[s..e], &[], true, false);
        }
    }

    fn only_matching(&self, out: &mut Vec<u8>, b: &Block) {
        let o = self.env.o;
        let chunk = &self.data[b.start..b.end];
        for s in &b.spans {
            let line = b.first_line + count_byte(NL, &chunk[..s.0]);
            let mut expanded = vec![];
            let text = match &o.replace {
                Some(tpl) => {
                    self.env.e.expand(tpl, chunk, *s, &mut expanded);
                    &expanded[..]
                }
                None => &chunk[s.0..s.1],
            };
            let mut at = 0;
            let mut k = 0;
            loop {
                let nl = memchr(NL, &text[at..]).map(|n| at + n);
                let mut end = nl.unwrap_or(text.len());
                if o.crlf && end > at && text[end - 1] == b'\r' {
                    end -= 1;
                }
                let hidden = o.replace.is_none() && s.1 > s.0 && end == at;
                if !hidden {
                    let off = (b.start + s.0) as u64;
                    self.p.prefix(out, line + k, Some(s.0 + 1), off, true);
                    self.p.piece(out, &text[at..end]);
                }
                match nl {
                    Some(n) if hidden || n + 1 < text.len() => at = n + 1,
                    _ => break,
                }
                k += 1;
            }
        }
    }

    fn vimgrep(&self, out: &mut Vec<u8>, b: &Block) {
        for s in &b.spans {
            let at = b.start + s.0;
            let start = line_begin(self.data, at).max(b.start);
            let line = b.first_line + count_byte(NL, &self.data[b.start..start]);
            let end = memchr(NL, &self.data[start..b.end]).map_or(b.end, |k| start + k + 1);
            let lo = at - start;
            let hi = (b.start + s.1)
                .min(self.text_end(start, end))
                .saturating_sub(start);
            let text = &self.data[start..end];
            let span = [(lo, hi.max(lo))];
            self.physical(out, line, Some(lo + 1), at, text, &span, true, true);
        }
    }

    /// Prints a block after `-r`. Returns whether its last output line is still open, because a
    /// replacement swallowed the newline.
    fn replaced(&self, out: &mut Vec<u8>, b: &Block, tpl: &str, open: bool) -> bool {
        let (new, landed) = self.p.replaced(tpl, &self.data[b.start..b.end], &b.spans);
        if new.is_empty() {
            return open;
        }
        let col = landed.first().map(|s| s.0 + 1);
        for (k, (s, e)) in lines(&new, 0, new.len()).enumerate() {
            let mut text_end = e - usize::from(new[e - 1] == NL);
            if self.env.o.crlf && text_end > s && new[text_end - 1] == b'\r' {
                text_end -= 1;
            }
            let spans = clip(&landed, s, text_end, true);
            let tail_open = e == new.len() && new[e - 1] != self.p.term();
            let mark = out.len();
            if !(k == 0 && open) {
                let line = b.first_line + k as u64;
                self.p.prefix(out, line, col, (b.start + s) as u64, true);
            }
            let text = if self.env.o.crlf && !tail_open && !b.spans.is_empty() {
                &new[s..s + self.p.body_len(&new[s..e])]
            } else {
                &new[s..e]
            };
            self.p.body(out, text, &spans, true, None);
            if tail_open && out.len() > mark {
                if out.last() == Some(&self.p.term()) {
                    out.pop();
                }
                if self.env.o.crlf && out.len() > mark && out.last() == Some(&b'\r') {
                    out.pop();
                }
            }
        }
        new[new.len() - 1] != self.p.term()
    }

    /// Prints one block in the human formats; returns whether the output line stays open.
    fn block(&self, out: &mut Vec<u8>, b: &Block, alone: bool, open: bool) -> bool {
        let o = self.env.o;
        if o.only_matching || o.vimgrep {
            if open {
                self.p.line_term(out);
            }
            if b.spans.is_empty() {
                if alone {
                    self.whole_lines(out, b);
                }
            } else if o.only_matching {
                self.only_matching(out, b);
            } else {
                self.vimgrep(out, b);
            }
            return false;
        }
        if let Some(tpl) = &o.replace {
            return self.replaced(out, b, tpl, open);
        }
        if open {
            self.p.line_term(out);
        }
        let col = b.spans.first().map(|s| s.0 + 1);
        for (k, (s, e)) in lines(self.data, b.start, b.end).enumerate() {
            let spans = if self.env.color {
                clip(&b.spans, s - b.start, self.text_end(s, e) - b.start, true)
            } else {
                vec![]
            };
            let line = b.first_line + k as u64;
            let text = &self.data[s..e];
            self.physical(out, line, col, s, text, &spans, true, !b.spans.is_empty());
        }
        false
    }

    /// The `-A` lines after a spent budget: each is matched on its own.
    fn after_tail(
        &self,
        out: &mut Vec<u8>,
        from: usize,
        to: usize,
        first: u64,
        tail: Vec<LineMatch>,
    ) {
        let (mut at, mut line) = (from, first);
        for l in tail {
            let start = from + l.start;
            self.context(out, at, start, line);
            let b = Block {
                start,
                end: from + l.full_end,
                first_line: first + l.number - 1,
                line_count: 1,
                spans: l.spans,
            };
            if self.env.o.json {
                self.json_block(out, &b);
            } else if self.block(out, &b, true, false) {
                self.p.line_term(out);
            }
            at = b.end;
            line = b.first_line + 1;
        }
        self.context(out, at, to, line);
    }
}

/// Searches `data` as one haystack. `binary_at` is the NUL a full binary scan reports.
fn search(
    env: Env,
    path: &[u8],
    data: &[u8],
    binary_at: Option<usize>,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let start = Instant::now();
    let o = env.o;
    let limit = env.file_limit();
    let shape = env.shape();
    let m = Multi {
        env,
        p: Printer::new(path, o, env.e, env.color),
        data,
    };
    let summary = o.quiet || (!o.json && o.mode != Mode::Lines);
    let spans = if limit == Some(0) {
        vec![]
    } else {
        collect(&env, data)?
    };
    let from = sink.buf.len();
    let finish = |h: &mut Hit, out: &[u8]| {
        if env.tracks() {
            h.printed = visible_len(&out[from..], env.color && !o.json);
        }
        h.elapsed = start.elapsed().as_nanos() as u64;
    };
    let cap = |n: usize| match binary_at {
        Some(at) if o.json => n.min(at) as u64,
        _ => n as u64,
    };
    if o.invert {
        return inverted(&m, spans, limit, binary_at, carry, sink, start);
    }
    let b = group(data, &spans, limit);
    let last_end = b.list.last().map_or(0, |l| l.end);
    let mut h = Hit {
        matched: !b.list.is_empty(),
        lines: b.lines,
        matches: b.matches,
        searched: cap(if b.cut_short && !b.list.is_empty() {
            last_end
        } else {
            data.len()
        }),
        ..Hit::default()
    };
    let spent = limit.is_some_and(|n| b.hits >= n);
    if summary {
        if h.matches == 0 && h.matched && !o.json {
            h.matches = 1;
        }
        if o.is_count() && !o.passthru && o.after > 0 && h.matched && spent && last_end < data.len()
        {
            let end = skip_lines(data, last_end, o.after, NL);
            let tail = scan_tail(&env, data, last_end, end)?;
            add_tail(&env, &mut h, &tail, last_end, data.len());
        }
        let lines = if o.mode == Mode::Count {
            h.matches
        } else {
            h.lines
        };
        if o.mode == Mode::Lines {
            h.matched = !b.list.is_empty();
        } else {
            h.matched = env.summary(&m.p, &mut sink.buf, lines, h.matches);
        }
        h.elapsed = start.elapsed().as_nanos() as u64;
        sink.tick()?;
        return Ok(h);
    }
    let alone = b.matches == 0;
    let out = &mut sink.buf;
    let passthru = o.passthru;
    let context = shape == Shape::Context;
    if (passthru && !data.is_empty() && !(limit == Some(0) && data.is_empty()))
        || !b.list.is_empty()
    {
        if o.json {
            m.p.json_begin(out);
        } else if o.use_heading() {
            m.p.heading(out, !carry.printed_any);
            carry.printed_any = true;
        } else if context && carry.printed_any {
            m.p.group_sep(out);
        }
    } else {
        h.elapsed = start.elapsed().as_nanos() as u64;
        return Ok(h);
    }
    let (mut at, mut line, mut open, mut any) = (0, 1, false, false);
    let close = |out: &mut Vec<u8>, open: &mut bool| {
        if std::mem::take(open) {
            m.p.line_term(out);
        }
    };
    for (i, blk) in b.list.iter().enumerate() {
        if blk.start > at {
            if passthru {
                close(out, &mut open);
                m.context(out, at, blk.start, line);
            } else if context {
                let (mut from, mut n) = back_lines(data, blk.start, o.before, NL);
                if from < at {
                    n = count_lines(&data[at..blk.start], NL);
                    from = at;
                }
                if !o.json && any && from > at {
                    close(out, &mut open);
                    m.p.group_sep(out);
                }
                if from < blk.start {
                    close(out, &mut open);
                    m.context(out, from, blk.start, blk.first_line - n);
                }
            }
            if !o.json {
                close(out, &mut open);
            }
        }
        if o.json {
            m.json_block(out, blk);
        } else {
            open = m.block(out, blk, alone, open);
        }
        (at, line, any) = (blk.end, blk.first_line + blk.line_count, true);
        if context && o.after > 0 && at < data.len() {
            let next = b.list.get(i + 1).map_or(data.len(), |n| n.start);
            let end = skip_lines(data, at, o.after, NL).min(next);
            if end > at {
                close(out, &mut open);
                let reached = b.cut_short || limit.is_some_and(|n| b.matches >= n);
                if i + 1 == b.list.len() && reached {
                    let tail = scan_tail(&env, data, at, end)?;
                    add_tail(&env, &mut h, &tail, at, data.len());
                    h.searched = cap(h.searched as usize);
                    m.after_tail(out, at, end, line, tail);
                } else {
                    m.context(out, at, end, line);
                }
                line += count_lines(&data[at..end], NL);
                at = end;
            }
        }
    }
    if passthru && at < data.len() {
        close(out, &mut open);
        m.context(out, at, data.len(), line);
    }
    close(out, &mut open);
    if context && !o.json {
        carry.printed_any = true;
    }
    finish(&mut h, out);
    if o.json {
        m.p.json_end(out, &h, binary_at.map(|n| n as u64), true);
    }
    sink.tick()?;
    Ok(h)
}

fn add_tail(env: &Env, h: &mut Hit, tail: &[LineMatch], from: usize, len: usize) {
    h.lines += tail.len() as u64;
    h.matches += env.match_total(tail);
    h.searched = tail.last().map_or(len, |l| from + l.full_end) as u64;
}

fn inverted(
    m: &Multi,
    spans: Vec<MSpan>,
    limit: Option<u64>,
    binary_at: Option<usize>,
    carry: &mut Carry,
    sink: &mut Sink,
    start: Instant,
) -> Res<Hit> {
    let o = m.env.o;
    // Lines after a spent budget are context here, whatever they hold.
    let env = Env {
        extends: false,
        ..m.env
    };
    let blocks = group(m.data, &spans, None);
    // Every line a match touches counts as matched, one by one.
    let mut covered = vec![];
    for b in &blocks.list {
        for (k, (s, e)) in lines(m.data, b.start, b.end).enumerate() {
            covered.push(LineMatch {
                number: b.first_line + k as u64,
                start: s,
                full_end: e,
                spans: vec![],
            });
        }
    }
    let mut search = Search::new(env, m.p.raw_path, Origin::Explicit, carry, sink);
    search.set_multiline(start, limit, binary_at.filter(|_| o.json).map(|n| n as u64));
    if env.passthru() {
        search.found(m.data, covered)?;
    } else {
        let found = crate::search::invert_lines(m.data, &covered, limit);
        search.found(m.data, found)?;
    }
    search.finish_inverted(m.data.len() as u64)
}

/// Reads all of `r` and searches it.
pub fn run(
    env: Env,
    path: &[u8],
    origin: Origin,
    r: &mut dyn Read,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let mut raw = vec![];
    r.read_to_end(&mut raw).map_err(Fail::Read)?;
    buffer(env, path, origin, raw, carry, sink)
}

pub fn buffer(
    env: Env,
    path: &[u8],
    origin: Origin,
    raw: Vec<u8>,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let o = env.o;
    let (mut dec, skip) = Decoder::sniff(o.encoding, &raw);
    let decoded;
    let data = if dec.is_pass() {
        &raw[skip..]
    } else {
        let mut out = vec![];
        dec.decode(&raw[skip..], true, &mut out);
        decoded = out;
        &decoded[..]
    };
    text(env, path, origin, data, carry, sink)
}

/// Searches a document that is already decoded.
pub fn text(
    env: Env,
    path: &[u8],
    origin: Origin,
    data: &[u8],
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let o = env.o;
    let p = Printer::new(path, o, env.e, env.color);
    if !o.text {
        if let Some(at) = memchr(0, &data[..data.len().min(BLOCK)]) {
            return binary(env, path, origin, data, at, carry, sink);
        }
        if env.lists_text_only(origin) && memchr(0, data).is_some() {
            return Ok(env.skipped_binary());
        }
        if let Some((cut, at)) = late_nul(&env, origin, data)? {
            let pre = search(env, path, &data[..cut], None, carry, sink)?;
            let note = env.binary_hit(&p, &mut sink.buf, at as u64, at as u64);
            sink.tick()?;
            return Ok(Hit {
                matched: true,
                lines: pre.lines + 1,
                matches: pre.matches + 1,
                searched: at as u64,
                printed: pre.printed + note.printed,
                elapsed: pre.elapsed,
            });
        }
    }
    search(env, path, data, None, carry, sink)
}

fn binary(
    env: Env,
    path: &[u8],
    origin: Origin,
    data: &[u8],
    at: usize,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let o = env.o;
    if o.limit == Some(0) {
        return Ok(Hit::default());
    }
    if origin == Origin::Walked && !o.binary {
        return Ok(env.skipped_binary());
    }
    let full = o.json
        || o.is_count()
        || (o.stats && matches!(o.mode, Mode::List | Mode::FilesWithoutMatch));
    if full {
        return search(env, path, data, Some(at), carry, sink);
    }
    let spans = collect(&env, data)?;
    let hit = if o.invert {
        group(data, &spans, None).lines < count_lines(data, NL)
    } else {
        !spans.is_empty()
    };
    let p = Printer::new(path, o, env.e, env.color);
    let searched = data.len() as u64;
    let h = if hit {
        env.binary_hit(&p, &mut sink.buf, at as u64, searched)
    } else {
        env.binary_miss(&p, &mut sink.buf, searched)
    };
    sink.tick()?;
    Ok(h)
}

/// The first printed block of a named file that holds a NUL past the first 64 KiB: its start and
/// the NUL.
fn late_nul(env: &Env, origin: Origin, data: &[u8]) -> Res<Option<(usize, usize)>> {
    let o = env.o;
    if origin != Origin::Explicit
        || o.mode != Mode::Lines
        || o.quiet
        || o.json
        || o.passthru
        || o.invert
        || env.shape() != Shape::Plain
        || o.limit.is_some()
        || data.len() <= BLOCK
        || memchr(0, &data[BLOCK..]).is_none()
    {
        return Ok(None);
    }
    for s in collect(env, data)? {
        let lo = engine::line_begin(data, s.start);
        if let Some(k) = memchr(0, &data[lo..s.block_end]) {
            return Ok(Some((lo, lo + k)));
        }
    }
    Ok(None)
}
