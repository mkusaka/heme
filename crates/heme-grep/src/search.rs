//! Searching one input: streaming, context windows, `-m` budgets, binary detection and the
//! per-file parts of each output mode.
//!
//! A file is read in blocks and handed to [`Search::part`] as whole lines. The first NUL byte is
//! where the rules get subtle: what still prints depends on the 64 KiB block ripgrep would have
//! read it in, so the search never prints past the point where a later NUL could change the result.
use crate::cli::{Mmap, Mode, Options};
use crate::decode::{BOM_PEEK, Decoder};
use crate::engine::{self, Engine, LineMatch, NL, Span, count_byte, line_begin};
use crate::output::{Hit, Printer, visible_len};
use crate::parallel::Found;
use crate::sink::{CHUNK, Fail, Res, Sink};
use memchr::{memchr, memrchr};
use std::collections::VecDeque;
use std::fs::File;
use std::io::Read;
use std::time::Instant;

pub const BLOCK: usize = 65_536;
const STEP: usize = 1 << 18;
/// Regular files up to this size are read in one go.
const WHOLE: usize = 1 << 21;
/// Decoded inputs are examined for NUL one raw read of this size at a time.
const DECODE_STEP: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Walked,
    Explicit,
}

/// What a search needs besides the options: shared by all files of a run.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub o: &'a Options,
    pub e: &'a Engine,
    pub color: bool,
    /// Matches in a spent budget's `-A` tail are still recognized.
    pub extends: bool,
}

/// How a file's output is shaped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Quiet,
    Plain,
    Context,
}

impl Env<'_> {
    fn lines_or_json(&self) -> bool {
        self.o.mode == Mode::Lines || self.o.json
    }

    pub fn shape(&self) -> Shape {
        if self.o.quiet {
            Shape::Quiet
        } else if self.o.passthru || !self.lines_or_json() {
            Shape::Plain
        } else if self.o.before > 0 || self.o.after > 0 {
            Shape::Context
        } else {
            Shape::Plain
        }
    }

    pub fn passthru(&self) -> bool {
        self.o.passthru && self.lines_or_json()
    }

    fn treat_as_binary(&self, origin: Origin) -> bool {
        origin == Origin::Explicit || self.o.binary
    }

    /// Whether a NUL anywhere keeps a file out of the listing: these modes list what does not match,
    /// and that cannot be said of binary data in a walked file.
    pub fn lists_text_only(&self, origin: Origin) -> bool {
        let o = self.o;
        !self.treat_as_binary(origin)
            && (o.mode == Mode::FilesWithoutMatch || (o.mode == Mode::List && o.invert))
    }

    pub fn tracks(&self) -> bool {
        self.o.json || self.o.stats
    }

    /// Modes that keep counting past a NUL instead of stopping at it.
    fn scans_binary_fully(&self) -> bool {
        self.o.json
            || self.o.is_count()
            || (self.o.stats && matches!(self.o.mode, Mode::List | Mode::FilesWithoutMatch))
    }

    fn budget_spent(&self) -> bool {
        self.o.limit == Some(0)
    }

    /// The `-m` budget of one file; modes that need one hit stop at the first.
    pub fn file_limit(&self) -> Option<u64> {
        let o = self.o;
        let one = o.quiet || matches!(o.mode, Mode::List | Mode::FilesWithoutMatch);
        if self.budget_spent() {
            Some(0)
        } else if !self.tracks()
            && one
            && !(o.mode == Mode::FilesWithoutMatch && self.late_nul(Origin::Walked))
        {
            Some(1)
        } else {
            o.limit
        }
    }

    /// Whether ripgrep's reading strategy decides what a NUL past the first block does.
    fn late_nul(&self, origin: Origin) -> bool {
        let o = self.o;
        let mapped = o.mmap == Mmap::Always;
        let lines = o.mode == Mode::Lines && !o.quiet;
        (origin == Origin::Explicit || mapped)
            && (lines || (mapped && !self.treat_as_binary(origin)))
            && !o.text
            && !o.null_data
            && !o.multiline
            && matches!(
                o.encoding,
                crate::cli::Encoding::Auto | crate::cli::Encoding::None
            )
    }

    fn late_buffered(&self) -> bool {
        self.shape() == Shape::Plain && !self.o.passthru && !self.scans_binary_fully()
    }

    /// Whether a NUL that stops a walked file also withdraws its summary output.
    fn walked_summary_quits(&self) -> bool {
        let o = self.o;
        if o.mode == Mode::FilesWithoutMatch {
            return true;
        }
        if o.quiet {
            return self.tracks();
        }
        !o.json && (o.is_count() || (o.stats && o.mode == Mode::List))
    }

    fn summary_keeps_after(&self) -> bool {
        (self.o.after > 0 || self.o.passthru)
            && self.o.limit.is_some()
            && !self.budget_spent()
            && self.late_nul(Origin::Walked)
            && self.walked_summary_quits()
    }

    fn count_keeps_window(&self) -> bool {
        self.o.is_count()
            && self.o.after > 0
            && !self.o.passthru
            && self.o.limit.is_some()
            && self.extends
    }

    /// Whether only the number of matching lines matters.
    pub fn count_only(&self) -> bool {
        let o = self.o;
        !self.count_keeps_window()
            && !self.summary_keeps_after()
            && !o.multiline
            && !self.tracks()
            && !(o.passthru && o.mode == Mode::Lines)
            && (o.quiet
                || matches!(o.mode, Mode::List | Mode::FilesWithoutMatch)
                || (o.mode == Mode::Count && (!o.only_matching || o.invert))
                || (o.mode == Mode::CountMatches && o.invert))
    }

    /// Whether spans have to be collected. `positive` ignores `-v`.
    pub fn wants_spans(&self, positive: bool) -> bool {
        let o = self.o;
        let inv = o.invert && !positive;
        o.json
            || o.only_matching
            || o.vimgrep
            || (o.stats && !inv)
            || self.color
            || o.show_column()
            || o.replace.is_some()
            || (o.mode == Mode::CountMatches && !inv)
    }

    /// Early modes can finish within the first block, so they read less up front.
    fn stops_early(&self) -> bool {
        let o = self.o;
        !o.null_data
            && !self.tracks()
            && !self.passthru()
            && self.shape() != Shape::Context
            && (o.quiet
                || matches!(o.mode, Mode::List | Mode::FilesWithoutMatch)
                || (o.mode == Mode::Lines && o.limit == Some(1)))
    }

    /// A line whose only match was the dropped empty one at the end still counts as one match,
    /// except where records or statistics list the matches themselves.
    pub fn match_total(&self, lines: &[LineMatch]) -> u64 {
        let floor = usize::from(!(self.o.json || (self.o.stats && !self.o.is_count())));
        lines.iter().map(|l| l.spans.len().max(floor) as u64).sum()
    }

    fn count_value(&self, lines: u64, matches: u64) -> u64 {
        if !self.o.invert && (self.o.mode == Mode::CountMatches || self.o.only_matching) {
            matches
        } else {
            lines
        }
    }

    /// Prints the `-c`, `-l` or `--files-without-match` line; returns whether the file counts as a
    /// match for the exit code.
    pub fn summary(&self, p: &Printer, out: &mut Vec<u8>, lines: u64, matches: u64) -> bool {
        let o = self.o;
        if o.mode == Mode::FilesWithoutMatch {
            let hit = lines == 0 && !self.budget_spent();
            if hit && !o.quiet {
                p.path_line(out);
            }
            return hit;
        }
        if !o.quiet {
            if o.is_count() && (lines > 0 || o.include_zero) {
                p.count_line(out, self.count_value(lines, matches));
            } else if lines > 0 && o.mode == Mode::List {
                p.path_line(out);
            }
        }
        lines > 0
    }

    /// The result of skipping a walked binary file.
    pub fn skipped_binary(&self) -> Hit {
        Hit {
            matched: self.o.mode == Mode::FilesWithoutMatch,
            ..Hit::default()
        }
    }

    /// The notice, path or nothing that a match inside binary data earns.
    pub fn binary_hit(&self, p: &Printer, out: &mut Vec<u8>, at: u64, searched: u64) -> Hit {
        let mut h = Hit {
            matched: true,
            lines: 1,
            matches: 1,
            searched,
            ..Hit::default()
        };
        match self.o.mode {
            Mode::FilesWithoutMatch => h.matched = false,
            _ if self.o.quiet => {}
            Mode::List => p.path_line(out),
            Mode::Count | Mode::CountMatches => p.count_line(out, 1),
            _ => {
                let from = out.len();
                p.binary_notice(out, false, at);
                if self.o.stats {
                    h.printed = visible_len(&out[from..], self.color);
                }
            }
        }
        h
    }

    pub fn binary_miss(&self, p: &Printer, out: &mut Vec<u8>, searched: u64) -> Hit {
        let without = self.o.mode == Mode::FilesWithoutMatch;
        if without && !self.o.quiet {
            p.path_line(out);
        }
        Hit {
            matched: without,
            searched,
            ..Hit::default()
        }
    }

    /// Finds the selected lines of `data`, which holds whole lines or records.
    pub fn scan(&self, data: &[u8], limit: Option<u64>, positive: bool) -> Res<Vec<LineMatch>> {
        let spans = self.wants_spans(positive);
        let invert = self.o.invert && !positive;
        if self.o.null_data {
            return self.scan_records(data, limit, spans, invert);
        }
        if !invert {
            return Ok(self.e.scan(data, limit, spans, self.o.crlf)?);
        }
        let found = self.e.scan(data, None, false, self.o.crlf)?;
        Ok(invert_lines(data, &found, limit))
    }

    fn count(&self, data: &[u8], limit: Option<u64>) -> Res<u64> {
        if self.o.null_data {
            return Ok(self.scan(data, limit, false)?.len() as u64);
        }
        if !self.o.invert {
            return Ok(self.e.count(data, limit, self.o.crlf)?);
        }
        if limit.is_some() {
            return Ok(self.scan(data, limit, false)?.len() as u64);
        }
        Ok(count_lines(data, NL) - self.e.count(data, None, self.o.crlf)?)
    }

    /// Scans a range of whole lines for the parallel search.
    pub fn scan_range(&self, data: &[u8]) -> Res<Found> {
        if self.count_only() {
            self.count(data, None).map(Found::Count)
        } else {
            self.scan(data, None, false).map(Found::Lines)
        }
    }

    fn scan_records(
        &self,
        data: &[u8],
        limit: Option<u64>,
        want: bool,
        invert: bool,
    ) -> Res<Vec<LineMatch>> {
        let mut out = vec![];
        let (mut at, mut number) = (0, 0);
        while at < data.len() && limit.is_none_or(|n| (out.len() as u64) < n) {
            let end = memchr(0, &data[at..]).map_or(data.len(), |k| at + k);
            number += 1;
            let mut spans = self.record_spans(&data[at..end], want)?;
            if spans.is_empty() == invert {
                if invert {
                    spans.clear();
                }
                out.push(LineMatch {
                    number,
                    start: at,
                    full_end: (end + 1).min(data.len()),
                    spans,
                });
            }
            at = end + 1;
        }
        Ok(out)
    }

    fn record_spans(&self, rec: &[u8], want: bool) -> Res<Vec<Span>> {
        if want && self.e.kind == engine::Kind::Literals && !rec.is_empty() {
            let mut out = vec![];
            for l in self.e.scan(rec, None, true, false)? {
                out.extend(l.spans.iter().map(|s| (s.0 + l.start, s.1 + l.start)));
            }
            return Ok(out);
        }
        if !want {
            return Ok(self.e.find(rec, 0)?.map(|_| (0, 0)).into_iter().collect());
        }
        Ok(self.e.spans(rec)?)
    }
}

pub fn count_lines(data: &[u8], term: u8) -> u64 {
    match data.last() {
        None => 0,
        Some(b) => count_byte(term, data) + u64::from(*b != term),
    }
}

pub fn invert_lines(data: &[u8], found: &[LineMatch], limit: Option<u64>) -> Vec<LineMatch> {
    let mut out = vec![];
    let (mut at, mut number, mut k) = (0, 1, 0);
    while at < data.len() && limit.is_none_or(|n| (out.len() as u64) < n) {
        if let Some(f) = found.get(k)
            && f.start == at
        {
            k += 1;
            at = f.full_end;
            number += 1;
            continue;
        }
        let end = memchr(NL, &data[at..]).map_or(data.len(), |n| at + n + 1);
        out.push(LineMatch {
            number,
            start: at,
            full_end: end,
            spans: vec![],
        });
        at = end;
        number += 1;
    }
    out
}

/// The offset after `n` more lines from `at`.
pub fn skip_lines(data: &[u8], mut at: usize, n: u64, term: u8) -> usize {
    let mut left = n;
    while left > 0 && at < data.len() {
        at = memchr(term, &data[at..]).map_or(data.len(), |k| at + k + 1);
        left -= 1;
    }
    at
}

/// The start of the `n` lines before `at` (a line start), and how many there were.
pub fn back_lines(data: &[u8], mut at: usize, n: u64, term: u8) -> (usize, u64) {
    let mut moved = 0;
    while moved < n && at > 0 {
        let body = if data[at - 1] == term { at - 1 } else { at };
        at = memrchr(term, &data[..body]).map_or(0, |k| k + 1);
        moved += 1;
    }
    (at, moved)
}

/// Output state that outlives a file: whether anything was printed before it.
#[derive(Default)]
pub struct Carry {
    pub printed_any: bool,
}

/// Lines waiting to become `-B` context, and what was printed last.
#[derive(Default)]
struct Window {
    pending: VecDeque<(u64, u64, Vec<u8>)>,
    last_match: u64,
    last_printed: u64,
    last_end: u64,
}

pub struct Search<'a> {
    env: Env<'a>,
    p: Printer<'a>,
    shape: Shape,
    origin: Origin,
    carry: &'a mut Carry,
    sink: &'a mut Sink,
    win: Window,
    start: Instant,
    /// Offset and line number of the first byte not yet handed to [`Search::part`].
    base: u64,
    line_no: u64,
    remaining: Option<u64>,
    lines: u64,
    matches: u64,
    started: bool,
    /// Where a spent budget stopped the search.
    stopped: Option<u64>,
    /// The last line a spent budget still owes as `-A` context.
    stop_line: Option<u64>,
    done: bool,
    binary_at: Option<u64>,
    printed: u64,
    last_match_end: u64,
}

impl<'a> Search<'a> {
    pub fn new(
        env: Env<'a>,
        path: &'a [u8],
        origin: Origin,
        carry: &'a mut Carry,
        sink: &'a mut Sink,
    ) -> Search<'a> {
        Search {
            p: Printer::new(path, env.o, env.e, env.color),
            shape: env.shape(),
            remaining: env.file_limit(),
            env,
            origin,
            carry,
            sink,
            win: Window::default(),
            start: Instant::now(),
            base: 0,
            line_no: 1,
            lines: 0,
            matches: 0,
            started: false,
            stopped: None,
            stop_line: None,
            done: false,
            binary_at: None,
            printed: 0,
            last_match_end: 0,
        }
    }

    /// Prepares a search whose matches were found by the multiline scanner.
    pub fn set_multiline(&mut self, start: Instant, limit: Option<u64>, binary_at: Option<u64>) {
        self.start = start;
        self.remaining = limit;
        self.binary_at = binary_at;
        if self.env.passthru() && self.shape != Shape::Quiet {
            // Every uncovered line is selected; only `-m 0` suppresses them.
            self.remaining = None;
        }
    }

    pub fn finish_inverted(mut self, len: u64) -> Res<Hit> {
        let searched = self.binary_at.unwrap_or(len);
        if self.env.wants_spans(false) || self.env.o.mode != Mode::Lines {
            self.matches = if self.env.o.mode == Mode::Lines {
                0
            } else {
                self.lines
            };
        }
        self.finish_searched(searched)
    }

    fn hit(&self, matched: bool, searched: u64) -> Hit {
        Hit {
            matched,
            lines: self.lines,
            matches: self.matches,
            searched,
            printed: self.printed,
            elapsed: self.start.elapsed().as_nanos() as u64,
        }
    }

    /// Runs `f` against the output buffer and adds what it printed to the statistics.
    fn emit(&mut self, f: impl FnOnce(&mut Self, &mut Vec<u8>) -> Res<()>) -> Res<()> {
        let mut buf = std::mem::take(&mut self.sink.buf);
        let from = buf.len();
        let r = f(self, &mut buf);
        if self.env.tracks() {
            self.printed += visible_len(&buf[from..], self.env.color && !self.env.o.json);
        }
        self.sink.buf = buf;
        r?;
        self.sink.tick()
    }

    /// Prints the file's opening record or heading once.
    fn begin(&mut self, out: &mut Vec<u8>) {
        if self.started {
            return;
        }
        if self.env.o.json {
            self.p.json_begin(out);
            self.started = true;
        } else if self.env.o.use_heading() {
            self.p.heading(out, !self.carry.printed_any);
            self.carry.printed_any = true;
            self.started = true;
        }
    }

    fn put(&self, out: &mut Vec<u8>, line: u64, at: u64, text: &[u8], spans: &[Span], hit: bool) {
        if self.env.o.json {
            self.p.json_line(out, line, at, text, spans, hit, false);
        } else {
            self.p.line(out, line, at, text, spans, hit);
        }
    }

    /// Searches `part`, whole lines that start at `self.base`.
    fn part(&mut self, part: &[u8]) -> Res<()> {
        let env = self.env;
        if env.count_only() {
            let n = env.count(part, self.remaining)?;
            self.lines += n;
            self.spend(n, None, None);
            self.base += part.len() as u64;
            return Ok(());
        }
        if self.stop_line.is_some() {
            return self.after_tail(part);
        }
        let positive = env.passthru() && env.o.invert;
        let limit = if positive { None } else { self.remaining };
        let found = env.scan(part, limit, positive)?;
        self.found(part, found)
    }

    /// Handles the matches of `part`; the scan may have run on another thread.
    pub fn found(&mut self, part: &[u8], mut found: Vec<LineMatch>) -> Res<()> {
        let env = self.env;
        let o = env.o;
        let term = self.p.term();
        let passthru = env.passthru();
        let positive = passthru && o.invert;
        let keeps_after = env.summary_keeps_after();
        let extend = o.after > 0 && !o.passthru && o.limit.is_some() && env.extends;
        let has_tail = self.shape == Shape::Context
            || ((extend || env.tracks()) && o.is_count() && !o.passthru)
            || keeps_after;
        let raw = found.len() as u64;
        // A budget met here still owes the lines after its last match.
        let mut stop = None;
        if has_tail
            && (o.after > 0 || (keeps_after && o.passthru))
            && self.remaining.is_some_and(|left| left > 0 && left <= raw)
        {
            let last = found[found.len() - 1].number;
            stop = Some(if keeps_after && o.passthru {
                u64::MAX
            } else {
                (self.line_no - 1)
                    .saturating_add(last)
                    .saturating_add(o.after)
            });
            if extend {
                let from = found[found.len() - 1].full_end;
                let to = skip_lines(part, from, o.after, term);
                for mut l in self.scan_tail(part, from, to)? {
                    l.number += last;
                    l.start += from;
                    l.full_end += from;
                    found.push(l);
                }
            }
        }
        let mut n = found.len() as u64;
        let mut matches = if env.wants_spans(positive) {
            env.match_total(&found)
        } else {
            0
        };
        if positive {
            matches = 0;
            n = if self.shape == Shape::Quiet {
                let inv = count_lines(part, term) - raw;
                self.remaining.map_or(inv, |r| inv.min(r))
            } else {
                0
            };
        }
        if self.shape == Shape::Quiet {
        } else if passthru {
            if !env.budget_spent() {
                let mut selected = 0;
                self.emit(|s, out| {
                    selected = s.passthru(out, part, &found);
                    Ok(())
                })?;
                if positive {
                    n = selected;
                }
            }
        } else if self.shape == Shape::Context {
            self.emit(|s, out| s.window(out, part, &found, stop))?;
        } else if (o.json || o.mode == Mode::Lines) && n > 0 {
            let by_span = o.vimgrep
                && !o.json
                && !o.only_matching
                && o.replace.is_none()
                && o.max_columns.is_none();
            let mut rest = &found[..];
            while !rest.is_empty() {
                let l = &rest[0];
                if by_span && l.spans.len() * (l.full_end - l.start) > CHUNK {
                    // The line repeats for every match, so it cannot be collected first.
                    for span in &l.spans {
                        self.emit(|s, out| {
                            s.begin(out);
                            let text = &part[l.start..l.full_end];
                            let (line, at) = (s.line_no - 1 + l.number, s.base + l.start as u64);
                            s.put(out, line, at, text, &[*span], true);
                            Ok(())
                        })?;
                    }
                    rest = &rest[1..];
                    continue;
                }
                self.emit(|s, out| {
                    s.begin(out);
                    let mut done = 0;
                    for l in rest {
                        let text = &part[l.start..l.full_end];
                        let (line, at) = (s.line_no - 1 + l.number, s.base + l.start as u64);
                        s.put(out, line, at, text, &l.spans, true);
                        done += 1;
                        if out.len() >= CHUNK {
                            break;
                        }
                    }
                    rest = &rest[done..];
                    Ok(())
                })?;
            }
        }
        self.lines += n;
        self.matches += matches;
        if n > 0 {
            if passthru {
                if !positive || self.shape == Shape::Quiet {
                    let spent = if positive { n } else { raw };
                    self.remaining = self.remaining.map(|r| r.saturating_sub(spent));
                }
            } else {
                let mut end = found[found.len() - 1].full_end;
                self.last_match_end = self.base + end as u64;
                if stop.is_some() && !extend && env.tracks() {
                    end = skip_lines(part, end, o.after, term);
                }
                self.spend(raw, Some(self.base + end as u64), stop);
            }
        }
        self.advance(part);
        Ok(())
    }

    fn advance(&mut self, part: &[u8]) {
        self.base += part.len() as u64;
        self.line_no += count_byte(self.p.term(), part);
        if self.stop_line.is_some_and(|s| self.line_no > s) {
            self.done = true;
        }
    }

    fn spend(&mut self, n: u64, stop_at: Option<u64>, stop_line: Option<u64>) {
        let Some(left) = self.remaining.filter(|_| n > 0) else {
            return;
        };
        self.remaining = Some(left.saturating_sub(n));
        if left <= n {
            self.stopped = stop_at.or(self.stopped);
            self.stop_line = stop_line;
            self.done = stop_line.is_none();
        }
    }

    /// Whether the budget allows no more output.
    fn exhausted(&mut self) -> bool {
        if self.remaining == Some(0)
            && self.stop_line.is_none()
            && (!self.env.passthru() || self.env.budget_spent())
        {
            self.done = true;
        }
        self.done
    }

    /// Searches lines owed after the budget was met in an earlier part.
    fn after_tail(&mut self, part: &[u8]) -> Res<()> {
        let env = self.env;
        let stop = self.stop_line.unwrap_or(0);
        if self.line_no <= stop {
            let left = (stop - self.line_no).saturating_add(1);
            let end = skip_lines(part, 0, left, self.p.term());
            let extend = env.o.after > 0 && !env.o.passthru && env.extends;
            let found = if extend {
                self.scan_tail(part, 0, end)?
            } else {
                vec![]
            };
            if self.shape == Shape::Context {
                self.emit(|s, out| s.window(out, &part[..end], &found, Some(stop)))?;
            }
            self.lines += found.len() as u64;
            if env.wants_spans(false) {
                self.matches += env.match_total(&found);
            }
            if let Some(l) = found.last() {
                self.last_match_end = self.base + l.full_end as u64;
            }
            if !extend {
                self.stopped = Some(self.base + end as u64);
            } else if !found.is_empty() {
                self.stopped = Some(self.last_match_end);
            }
        }
        self.advance(part);
        Ok(())
    }

    fn scan_tail(&self, data: &[u8], lo: usize, hi: usize) -> Res<Vec<LineMatch>> {
        scan_tail(&self.env, data, lo, hi)
    }

    /// Prints every line of `part`; returns how many inverted lines were selected.
    fn passthru(&mut self, out: &mut Vec<u8>, part: &[u8], found: &[LineMatch]) -> u64 {
        let invert = self.env.o.invert;
        let term = self.p.term();
        let (mut at, mut k, mut line, mut selected) = (0, 0, self.line_no, 0);
        while at < part.len() {
            let end = memchr(term, &part[at..]).map_or(part.len(), |n| at + n + 1);
            let l = found.get(k).filter(|l| l.start == at);
            k += usize::from(l.is_some());
            let hit = if !invert {
                l.is_some()
            } else if l.is_some() || self.remaining == Some(0) {
                false
            } else {
                self.remaining = self.remaining.map(|r| r - 1);
                selected += 1;
                true
            };
            self.begin(out);
            let off = self.base + at as u64;
            let text = &part[at..end];
            match l {
                Some(l) => self.put(out, line, off, text, &l.spans, hit),
                None if self.env.o.json => self.p.json_line(out, line, off, text, &[], hit, false),
                None => {
                    self.p.prefix(out, line, None, off, hit);
                    self.p.body(out, text, &[], hit, None);
                }
            }
            at = end;
            line += 1;
        }
        selected
    }

    /// Prints matches with their context, remembering what the next part may still need.
    fn window(
        &mut self,
        out: &mut Vec<u8>,
        part: &[u8],
        found: &[LineMatch],
        stop: Option<u64>,
    ) -> Res<()> {
        let first = self.line_no;
        let (mut at, mut line) = (0, first);
        for l in found {
            self.gap(out, part, at, l.start, line, stop)?;
            line = first - 1 + l.number;
            if stop.is_some_and(|s| line > s) {
                return Ok(());
            }
            for (n, off, text) in std::mem::take(&mut self.win.pending) {
                self.window_line(out, n, off, &text, &[], false)?;
            }
            let (off, text) = (self.base + l.start as u64, &part[l.start..l.full_end]);
            self.window_line(out, line, off, text, &l.spans, true)?;
            self.win.last_match = line;
            at = l.full_end;
            line += 1;
        }
        self.gap(out, part, at, part.len(), line, stop)
    }

    /// The unselected lines `part[at..end]`: `-A` lines print, the last `-B` lines wait.
    fn gap(
        &mut self,
        out: &mut Vec<u8>,
        part: &[u8],
        mut at: usize,
        end: usize,
        mut line: u64,
        stop: Option<u64>,
    ) -> Res<()> {
        let (before, after) = (self.env.o.before, self.env.o.after);
        let term = self.p.term();
        while at < end
            && self.win.last_match > 0
            && line - self.win.last_match <= after
            && stop.is_none_or(|s| line <= s)
        {
            let e = memchr(term, &part[at..end]).map_or(end, |k| at + k + 1);
            self.window_line(out, line, self.base + at as u64, &part[at..e], &[], false)?;
            at = e;
            line += 1;
        }
        if at >= end || before == 0 || stop.is_some_and(|s| line > s) {
            return Ok(());
        }
        let (from, kept) = back_lines(&part[at..end], end - at, before, term);
        if from > 0 {
            self.win.pending.clear();
        }
        let mut n = line + count_lines(&part[at..end], term) - kept;
        let mut pos = at + from;
        while pos < end {
            let e = memchr(term, &part[pos..end]).map_or(end, |k| pos + k + 1);
            let text = part[pos..e].to_vec();
            self.win
                .pending
                .push_back((n, self.base + pos as u64, text));
            pos = e;
            n += 1;
        }
        while self.win.pending.len() as u64 > before {
            self.win.pending.pop_front();
        }
        Ok(())
    }

    fn window_line(
        &mut self,
        out: &mut Vec<u8>,
        line: u64,
        offset: u64,
        text: &[u8],
        spans: &[Span],
        hit: bool,
    ) -> Res<()> {
        let o = self.env.o;
        // Under `-v` a context line is one the pattern matched, so its spans still show.
        let mut own = vec![];
        if o.invert
            && !hit
            && (o.json
                || o.only_matching
                || o.replace.is_some()
                || self.env.color
                || o.show_column())
        {
            own = self
                .env
                .e
                .scan(text, Some(1), true, o.crlf)?
                .pop()
                .map_or(vec![], |l| l.spans);
        }
        let spans = if own.is_empty() { spans } else { &own };
        let fresh = !self.started && (o.json || o.use_heading());
        self.begin(out);
        if !o.json {
            let w = &self.win;
            if !fresh
                && self.carry.printed_any
                && ((w.last_printed == 0 && !o.use_heading())
                    || (w.last_printed > 0 && offset > w.last_end))
            {
                self.p.group_sep(out);
            }
            self.carry.printed_any = true;
        }
        if o.json || hit || !own.is_empty() {
            if hit || o.json || o.only_matching {
                self.put(out, line, offset, text, spans, hit);
            } else {
                self.p
                    .prefix(out, line, spans.first().map(|s| s.0 + 1), offset, hit);
                self.p.body(out, text, spans, hit, o.replace.as_deref());
            }
        } else {
            self.p.prefix(out, line, None, offset, hit);
            self.p.body(out, text, &[], hit, None);
        }
        self.win.last_printed = line;
        self.win.last_end = offset + text.len() as u64;
        Ok(())
    }

    /// Ends a search that ran out of input or budget.
    fn finish(&mut self) -> Res<Hit> {
        let searched = self.stopped.or(self.binary_at).unwrap_or(self.base);
        self.finish_searched(searched)
    }

    fn finish_searched(&mut self, searched: u64) -> Res<Hit> {
        let env = self.env;
        let mut matched = self.lines > 0;
        if env.o.json {
            if self.started && self.shape != Shape::Quiet {
                let h = self.hit(true, searched);
                self.p
                    .json_end(&mut self.sink.buf, &h, self.binary_at, true);
            }
        } else if env.o.mode != Mode::Lines {
            matched = env.summary(&self.p, &mut self.sink.buf, self.lines, self.matches);
        }
        self.sink.tick()?;
        Ok(self.hit(matched, searched))
    }
}

/// Finds matches in the `-A` tail `data[lo..hi]` of a spent budget. Lines are judged one by one,
/// but a multiline pattern's spans are located against the surrounding text.
pub fn scan_tail(env: &Env, data: &[u8], lo: usize, hi: usize) -> Res<Vec<LineMatch>> {
    let o = env.o;
    let regex = matches!(env.e.kind, engine::Kind::Regex | engine::Kind::Pcre);
    let mut tail = env.scan(&data[lo..hi], None, false)?;
    let locate = env.wants_spans(false)
        && !o.invert
        && regex
        && (o.multiline || o.multiline_requested || o.null_data);
    if !locate {
        return Ok(tail);
    }
    let term = if o.null_data { 0 } else { NL };
    // A tail at the start of a block follows the previous block's terminator.
    let prefixed;
    let (hay, base) = if lo == 0 {
        prefixed = [&[term], data].concat();
        (&prefixed[..], 1)
    } else {
        (data, lo)
    };
    let record_end = o.null_data && engine::line_extends_after_matches(o);
    for l in &mut tail {
        let from = base + l.start;
        let mut to = base + l.full_end;
        if hay[to - 1] == term {
            to -= 1;
        }
        let subject = if record_end { &hay[..to] } else { hay };
        l.spans = tail_spans(env.e, subject, from, to, hay.len())?;
    }
    Ok(tail)
}

fn tail_spans(e: &Engine, hay: &[u8], lo: usize, to: usize, buffer_end: usize) -> Res<Vec<Span>> {
    let mut out: Vec<Span> = vec![];
    let mut at = lo;
    while at <= to {
        let Some((s, hi)) = e.find(hay, at)? else {
            break;
        };
        if s > to || s == buffer_end {
            break;
        }
        let end = hi.min(to);
        if end > s || (s == hi && out.last().is_none_or(|l| l.1 != s - lo)) {
            out.push((s - lo, end - lo));
        }
        if hi > to {
            break;
        }
        at = if end > s { end } else { s + 1 };
    }
    Ok(out)
}

/// Replays ripgrep's 64 KiB read buffer: it rolls to its last line end, and triples when one line
/// fills it. A NUL makes the whole buffer that receives it binary, so text may only be printed up
/// to `start`, where the next buffer can begin at the earliest.
struct Roll {
    cap: u64,
    start: u64,
    end: u64,
    peek: bool,
}

impl Roll {
    fn new(peek: bool) -> Roll {
        Roll {
            cap: BLOCK as u64,
            start: 0,
            end: 0,
            peek,
        }
    }

    /// Fills buffers while they end at or before `limit`. `data` starts at offset `base`.
    fn advance(&mut self, data: &[u8], base: u64, limit: u64) {
        loop {
            if self.end - self.start == self.cap {
                self.cap *= 3;
            }
            let next = if self.peek {
                BOM_PEEK as u64
            } else {
                self.start + self.cap
            };
            if next > limit {
                return;
            }
            self.peek = false;
            let (from, to) = ((self.end - base) as usize, (next - base) as usize);
            if let Some(k) = memrchr(NL, &data[from..to]) {
                self.start = self.end + k as u64 + 1;
            }
            self.end = next;
        }
    }
}

/// The input of one search: a descriptor, plus the decoder its first bytes call for.
struct Input<'r> {
    r: &'r mut dyn Read,
    dec: Option<Decoder>,
    eof: bool,
    /// Decoded bytes not yet searched; `head` of them are consumed.
    buf: Vec<u8>,
    head: usize,
    raw: Vec<u8>,
    /// Byte-order mark bytes dropped from the front.
    skipped: usize,
    /// Decoded length of ripgrep's first small read, or 0 when a mark used it up.
    peek_len: u64,
}

fn read_some(r: &mut dyn Read, buf: &mut Vec<u8>, n: usize) -> Res<usize> {
    let from = buf.len();
    buf.resize(from + n, 0);
    loop {
        match r.read(&mut buf[from..]) {
            Ok(k) => {
                buf.truncate(from + k);
                return Ok(k);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                buf.truncate(from);
                return Err(Fail::Read(e));
            }
        }
    }
}

impl<'r> Input<'r> {
    fn new(r: &'r mut dyn Read) -> Input<'r> {
        Input {
            r,
            dec: None,
            eof: false,
            buf: vec![],
            head: 0,
            raw: vec![],
            skipped: 0,
            peek_len: BOM_PEEK as u64,
        }
    }

    fn data(&self) -> &[u8] {
        &self.buf[self.head..]
    }

    fn consume(&mut self, n: usize) {
        self.head += n;
    }

    /// Reads up to `step` more bytes; returns the length of [`Input::data`] before the read.
    fn fill(&mut self, step: usize, o: &Options) -> Res<usize> {
        if self.head > 0 {
            self.buf.drain(..self.head);
            self.head = 0;
        }
        let before = self.buf.len();
        if self.dec.is_none() {
            // Enough for any byte-order mark, however short the first reads are.
            while self.raw.len() < BOM_PEEK && !self.eof {
                let want = if self.raw.is_empty() { step } else { BOM_PEEK };
                self.eof = read_some(self.r, &mut self.raw, want)? == 0;
            }
            let (mut dec, skip) = Decoder::sniff(o.encoding, &self.raw);
            self.skipped = skip;
            let raw = std::mem::take(&mut self.raw);
            if dec.is_pass() {
                self.buf = raw;
                self.head = skip;
                if skip > 0 {
                    self.peek_len = 0;
                }
            } else {
                // Decode one step at a time so a NUL is attributed to the read that held it.
                let first = &raw[skip..raw.len().min(DECODE_STEP)];
                if skip > 0 {
                    self.peek_len = 0;
                } else {
                    let k = first.len().min(BOM_PEEK);
                    dec.decode(&first[..k], false, &mut self.buf);
                    self.peek_len = self.buf.len() as u64;
                }
                let done = if skip > 0 {
                    0
                } else {
                    first.len().min(BOM_PEEK)
                };
                dec.decode(&first[done..], false, &mut self.buf);
                self.raw = raw[raw.len().min(DECODE_STEP)..].to_vec();
            }
            self.dec = Some(dec);
            return Ok(before);
        }
        let dec = self.dec.as_mut().unwrap();
        if dec.is_pass() {
            self.eof = read_some(self.r, &mut self.buf, step)? == 0;
            return Ok(before);
        }
        if self.raw.is_empty() && !self.eof {
            self.eof = read_some(self.r, &mut self.raw, DECODE_STEP)? == 0;
        }
        let n = self.raw.len().min(DECODE_STEP);
        dec.decode(&self.raw[..n], self.eof && n == 0, &mut self.buf);
        if n == 0 {
            return Ok(before);
        }
        self.raw.drain(..n);
        Ok(before)
    }

    fn at_eof(&self) -> bool {
        self.eof && self.raw.is_empty()
    }

    fn is_pass(&self) -> bool {
        self.dec.as_ref().is_none_or(Decoder::is_pass)
    }
}

fn nul_to_nl(buf: &mut [u8]) {
    let mut at = 0;
    while let Some(k) = memchr(0, &buf[at..]) {
        buf[at + k] = NL;
        at += k + 1;
    }
}

impl<'a> Search<'a> {
    /// Whether any remaining line matches once NUL bytes read as line breaks.
    fn binary_rest_matches(&mut self, input: &mut Input) -> Res<bool> {
        let head = input.head;
        nul_to_nl(&mut input.buf[head..]);
        loop {
            let data = input.data();
            let cut = if input.at_eof() {
                data.len()
            } else {
                memrchr(NL, data).map_or(0, |k| k + 1)
            };
            if cut > 0 && self.env.count(&data[..cut], Some(1))? > 0 {
                return Ok(true);
            }
            input.consume(cut);
            if input.at_eof() {
                return Ok(false);
            }
            let from = input.fill(STEP, self.env.o)?;
            nul_to_nl(&mut input.buf[from..]);
        }
    }

    /// Whether the first line of binary data matches: with `-B` or `--passthru`, any context line
    /// before a match ends the output, so only that line can earn the notice.
    fn binary_first_line(&self, data: &[u8], nul: usize) -> Res<bool> {
        if self.env.o.before > 0 && self.base > 0 {
            return Ok(false);
        }
        let line: &[u8] = if self.env.o.mmap == Mmap::Always && self.origin == Origin::Explicit {
            &data[..memchr(NL, data).map_or(data.len(), |k| k + 1)]
        } else if nul == 0 {
            b"\n"
        } else {
            &data[..memchr(NL, &data[..nul]).map_or(nul, |k| k + 1)]
        };
        Ok(self.env.count(line, Some(1))? > 0)
    }

    /// Ends the search at the NUL at `nul`; everything ripgrep still prints as text has been
    /// searched, and `input` holds the buffer with the NUL.
    fn finish_binary(&mut self, input: &mut Input, nul: u64) -> Res<Hit> {
        let env = self.env;
        let o = env.o;
        let explicit = env.treat_as_binary(self.origin);
        let elapsed = |s: &Self, matched, searched| {
            let mut h = s.hit(matched, searched);
            if !env.tracks() {
                (h.lines, h.matches) = (0, 0);
            }
            h
        };
        if env.lists_text_only(self.origin) {
            return Ok(elapsed(self, env.skipped_binary().matched, self.base));
        }
        // Only complete lines in ripgrep's first tiny read of a walked file print before the NUL.
        let peek = input.peek_len;
        let prefix = self.origin == Origin::Walked
            && peek > 0
            && (peek..BLOCK as u64).contains(&nul)
            && o.mmap != Mmap::Always
            && (!o.binary || env.stops_early())
            && !o.passthru
            && !o.is_count()
            && o.mode != Mode::FilesWithoutMatch;
        if prefix && nul > self.base && !self.done {
            let lim = (peek.saturating_sub(self.base) as usize).min(input.data().len());
            if let Some(k) = memrchr(NL, &input.data()[..lim]) {
                self.part(&input.buf[input.head..=input.head + k])?;
                input.consume(k + 1);
            }
            if self.exhausted() {
                self.binary_at = None;
                return self.finish();
            }
        }
        if self.lines > 0 {
            if o.mode == Mode::FilesWithoutMatch {
                return Ok(self.hit(false, self.base));
            }
            if !explicit && env.walked_summary_quits() {
                return Ok(elapsed(self, false, self.base));
            }
            if self.shape != Shape::Quiet {
                if o.json {
                    if self.started {
                        let h = self.hit(true, self.base);
                        self.p
                            .json_end(&mut self.sink.buf, &h, self.binary_at, true);
                    }
                } else if o.is_count() {
                    let n = env.count_value(self.lines, self.matches);
                    self.p.count_line(&mut self.sink.buf, n);
                } else if o.mode == Mode::List {
                    self.p.path_line(&mut self.sink.buf);
                } else {
                    self.emit(|s, out| {
                        s.p.binary_notice(out, !explicit, nul);
                        Ok(())
                    })?;
                }
            }
            self.sink.tick()?;
            return Ok(self.hit(true, self.base));
        }
        if !explicit || env.budget_spent() {
            return Ok(self.hit(false, self.base));
        }
        let (hit, searched) = if !o.quiet && o.mode == Mode::Lines && (o.before > 0 || o.passthru) {
            let rel = (nul - self.base) as usize;
            let hit = self.binary_first_line(input.data(), rel)?;
            (hit, nul)
        } else {
            (self.binary_rest_matches(input)?, nul)
        };
        let h = if hit {
            env.binary_hit(&self.p, &mut self.sink.buf, nul, searched)
        } else {
            env.binary_miss(&self.p, &mut self.sink.buf, searched)
        };
        self.sink.tick()?;
        Ok(h)
    }

    /// Finishes a named file the way ripgrep's read buffer would: the buffer that receives the NUL
    /// is binary from its first byte, `start`.
    fn finish_buffered(&mut self, input: &mut Input, nul: u64, start: u64) -> Res<Hit> {
        let env = self.env;
        if start > self.base {
            let n = (start - self.base) as usize;
            self.part(&input.buf[input.head..input.head + n])?;
            input.consume(n);
        }
        if self.exhausted() {
            self.binary_at = None;
            return self.finish();
        }
        self.binary_at = Some(nul);
        if self.lines == 0 && !env.budget_spent() {
            let hit = self.binary_rest_matches(input)?;
            let h = if hit {
                env.binary_hit(&self.p, &mut self.sink.buf, nul, self.base)
            } else {
                env.binary_miss(&self.p, &mut self.sink.buf, self.base)
            };
            self.sink.tick()?;
            return Ok(h);
        }
        if env.o.stats && self.binary_rest_matches(input)? {
            self.lines += 1;
            self.matches += 1;
        }
        self.finish_binary(input, nul)
    }

    /// Finishes a file ripgrep would memory-map: only its first 64 KiB was checked for NUL, so
    /// later lines are text until a printed one holds a NUL. `data` is the whole file.
    fn finish_mapped(&mut self, data: &[u8]) -> Res<Hit> {
        let env = self.env;
        let lo = self.base as usize;
        let hi = match self.stop_line {
            Some(s) if self.line_no > s => lo,
            Some(s) => skip_lines(data, lo, (s - self.line_no).saturating_add(1), NL),
            None => data.len(),
        };
        let explicit = env.treat_as_binary(self.origin);
        let stop = self.first_printed_nul(data, lo, hi)?;
        let Some(stop) = stop else {
            self.part(&data[lo..])?;
            return self.finish_searched(self.stopped.unwrap_or(data.len() as u64));
        };
        if env.o.json && explicit {
            self.binary_at = Some(stop.at as u64);
            self.part(&data[lo..])?;
            return self.finish();
        }
        if stop.line > lo {
            self.part(&data[lo..stop.line])?;
        }
        if !explicit && env.walked_summary_quits() {
            let slow = env.o.invert || env.o.passthru || !env.extends;
            let searched = if stop.is_match || slow {
                stop.at as u64
            } else {
                self.last_match_end
            };
            return Ok(self.hit(env.skipped_binary().matched, searched));
        }
        if self.exhausted() {
            return self.finish();
        }
        if self.shape == Shape::Context {
            let owed = std::mem::take(&mut self.win.pending);
            self.emit(|s, out| {
                for (n, off, text) in owed.iter().filter(|l| l.1 >= stop.owed as u64) {
                    s.window_line(out, *n, *off, text, &[], false)?;
                }
                Ok(())
            })?;
        }
        self.binary_at = Some(stop.at as u64);
        if !explicit || stop.is_match {
            self.base = stop.at as u64;
        }
        if stop.is_match && explicit {
            self.lines += 1;
            self.matches += 1;
        }
        if self.lines == 0 {
            let h = self.hit(false, self.base);
            if explicit {
                return Ok(env.binary_miss(&self.p, &mut self.sink.buf, self.base));
            }
            if env.o.json && self.started {
                self.p
                    .json_end(&mut self.sink.buf, &h, self.binary_at, false);
            }
            self.sink.tick()?;
            return Ok(h);
        }
        let mut none = std::io::empty();
        self.finish_binary(&mut Input::new(&mut none), stop.at as u64)
    }

    /// The first line in `data[lo..hi]` that prints and holds a NUL.
    fn first_printed_nul(&self, data: &[u8], lo: usize, hi: usize) -> Res<Option<PrintedNul>> {
        let o = self.env.o;
        let from = back_lines(data, lo, o.after, NL).0;
        let to = skip_lines(data, hi, o.before, NL);
        let found = self.env.scan(&data[from..to], None, false)?;
        let nul = |a: usize, b: usize| memchr(0, &data[a..b]).map(|k| a + k);
        let make = |at: usize, owed: Option<usize>| {
            let line = line_begin(data, at);
            PrintedNul {
                line,
                at,
                is_match: found.iter().any(|l| l.start + from == line),
                owed: owed.unwrap_or(line),
            }
        };
        if o.passthru {
            return Ok(nul(lo, hi).map(|at| make(at, None)));
        }
        let mut left = self.remaining;
        let mut seen = lo;
        for l in &found {
            let start = from + l.start;
            if start >= lo {
                match &mut left {
                    Some(0) => break,
                    Some(n) => *n -= 1,
                    None => {}
                }
            }
            let owed = back_lines(data, start, o.before, NL).0;
            let end = skip_lines(data, from + l.full_end, o.after, NL);
            let (a, b) = (owed.max(seen), end.min(hi));
            if a < b
                && let Some(at) = nul(a, b)
            {
                return Ok(Some(make(at, Some(owed))));
            }
            seen = seen.max(end);
        }
        Ok(None)
    }

    /// Searches `r` to its end. `file` is the same input when it is a regular file.
    pub fn run(self, r: &mut dyn Read, file: Option<(&File, u64)>) -> Res<Hit> {
        let step = match file {
            _ if self.env.stops_early() => BLOCK,
            Some((_, n)) if n <= WHOLE as u64 => n as usize + 1,
            Some(_) => STEP,
            None => BLOCK,
        };
        self.drive(Input::new(r), step, file)
    }

    fn drive(mut self, mut input: Input, mut step: usize, file: Option<(&File, u64)>) -> Res<Hit> {
        let env = self.env;
        let o = env.o;
        let mut roll: Option<Roll> = None;
        let term = self.p.term();
        let mut from = 0;
        while !self.exhausted() {
            let data = &input.buf[input.head..];
            let cut = match &roll {
                Some(r) => (r.start - self.base) as usize,
                None => memrchr(term, &data[from..]).map_or(0, |k| from + k + 1),
            };
            if cut > 0 {
                self.part(&data[..cut])?;
                input.consume(cut);
                if self.exhausted() {
                    break;
                }
            }
            if input.at_eof() {
                if !input.data().is_empty() {
                    self.part(input.data())?;
                    input.consume(input.data().len());
                }
                break;
            }
            let first = input.dec.is_none();
            from = input.fill(step, o)?;
            if step == BLOCK && file.is_some() && !first {
                step = STEP;
            }
            if first && file.is_some() {
                roll = self.roll_for(&input);
            }
            let data = &input.buf[input.head..];
            let nul = if o.text {
                None
            } else {
                memchr(0, &data[from.min(data.len())..]).map(|k| self.base + (from + k) as u64)
            };
            match nul {
                None => {
                    if let Some(r) = &mut roll {
                        r.advance(data, self.base, self.base + data.len() as u64);
                    }
                }
                Some(nul) => {
                    if let Some(r) = &mut roll {
                        r.advance(data, self.base, nul);
                    }
                    let start = roll.as_ref().map(|r| r.start);
                    if let Some(h) = self.at_nul(&mut input, nul, from, start, file)? {
                        return Ok(h);
                    }
                }
            }
        }
        let mut stopped = self.stopped;
        if stopped.is_some()
            && o.invert
            && !o.null_data
            && env.tracks()
            && self.binary_at.is_none()
            && file.is_some_and(|f| f.1 <= WHOLE as u64)
        {
            stopped = Some(self.whole_len(&mut input)?);
        }
        let size = file.map_or(self.base, |f| f.1.max(self.base));
        let unread = if self.done {
            size
        } else if o.null_data && input.is_pass() && file.is_some() {
            // The records of a file count a byte-order mark as searched.
            self.base + input.skipped as u64
        } else {
            self.base
        };
        self.finish_searched(stopped.or(self.binary_at).unwrap_or(unread))
    }

    /// The decoded length of the input. An inverted search of a file small enough to be read in one
    /// go reports all of it as searched, even when `-m` ended it early.
    fn whole_len(&self, input: &mut Input) -> Res<u64> {
        let mut len = self.base + input.data().len() as u64;
        while !input.at_eof() {
            input.consume(input.data().len());
            input.fill(STEP, self.env.o)?;
            len += input.data().len() as u64;
        }
        Ok(len)
    }

    /// The read-buffer replay a named regular file needs, once its first bytes are known.
    fn roll_for(&self, input: &Input) -> Option<Roll> {
        let env = self.env;
        let mapped = env.o.mmap == Mmap::Always && input.skipped == 0;
        (self.origin == Origin::Explicit
            && env.late_nul(self.origin)
            && env.late_buffered()
            && input.is_pass()
            && !mapped)
            .then(|| Roll::new(input.skipped == 0))
    }

    /// Reacts to the first NUL of `input`, at `nul`. The bytes from `from` on are the read that
    /// brought it, and `roll` is where the read buffer holding it starts. Returns nothing when the
    /// search goes on, because its mode scans binary data completely.
    fn at_nul(
        &mut self,
        input: &mut Input,
        nul: u64,
        from: usize,
        roll: Option<u64>,
        file: Option<(&File, u64)>,
    ) -> Res<Option<Hit>> {
        let env = self.env;
        if env.treat_as_binary(self.origin) && env.scans_binary_fully() {
            self.binary_at.get_or_insert(nul);
            if !input.is_pass() {
                let head = input.head;
                nul_to_nl(&mut input.buf[head + from..]);
            }
            return Ok(None);
        }
        if let Some((mut f, _)) = file
            && nul >= BLOCK as u64
            && env.late_nul(self.origin)
        {
            if let Some(start) = roll {
                return self.finish_buffered(input, nul, start).map(Some);
            }
            if env.o.mmap == Mmap::Always && input.is_pass() && input.skipped == 0 {
                use std::io::Seek;
                let mut whole = vec![];
                f.rewind().map_err(Fail::Read)?;
                f.read_to_end(&mut whole).map_err(Fail::Read)?;
                return self.finish_mapped(&whole).map(Some);
            }
        }
        // A small file is judged as a whole before these listings start, unless they stop early.
        if env.tracks()
            && env.lists_text_only(self.origin)
            && file.is_some_and(|f| f.1 <= WHOLE as u64)
        {
            return Ok(Some(env.skipped_binary()));
        }
        // Lines that end before the block holding the NUL were searched before it was read.
        let bound = if input.is_pass() {
            let skip = input.skipped as u64;
            ((nul + skip) / BLOCK as u64 * BLOCK as u64).saturating_sub(skip)
        } else {
            self.base + from as u64
        };
        let clean = bound.saturating_sub(self.base) as usize;
        if let Some(k) = memrchr(self.p.term(), &input.data()[..clean]) {
            let head = input.head;
            self.part(&input.buf[head..=head + k])?;
            input.consume(k + 1);
        }
        if self.exhausted() {
            return self.finish().map(Some);
        }
        self.binary_at = Some(nul);
        self.finish_binary(input, nul).map(Some)
    }

    pub fn env(&self) -> Env<'a> {
        self.env
    }

    /// Searches a decompressed stream. Unlike a plain file, its text prints right up to the NUL.
    pub fn run_decoded(mut self, r: &mut dyn Read, binary: Decoded) -> Res<Hit> {
        let env = self.env;
        let o = env.o;
        let full = env.scans_binary_fully();
        let (mut dec, mut started) = (Decoder::sniff(crate::cli::Encoding::None, b"").0, false);
        let mut chunk = vec![];
        let mut text: Vec<u8> = vec![];
        let (mut from, mut decoded) = (0, 0);
        let mut eof = false;
        // Past its first NUL an explicit stream is still counted, but no line of it prints.
        let mut hidden = Sink::new(crate::sink::Flush::Never);
        let mut suppress = false;
        while !self.exhausted() && !eof {
            chunk.clear();
            // One read at a time: a damaged tail only counts when the search gets that far.
            while !eof && (chunk.is_empty() || (!started && chunk.len() < BOM_PEEK)) {
                eof = read_some(r, &mut chunk, BLOCK)? == 0;
            }
            decoded += chunk.len() as u64;
            if started {
                dec.decode(&chunk, eof, &mut text);
            } else {
                started = true;
                let (d, skip) = Decoder::sniff(o.encoding, &chunk);
                dec = d;
                dec.decode(&chunk[skip..], eof, &mut text);
            }
            let mut cut = memrchr(NL, &text[from..]).map_or(0, |k| from + k + 1);
            if eof {
                cut = text.len();
            }
            if !o.text {
                if self.binary_at.is_none()
                    && let Some(k) = memchr(0, &text[from..])
                {
                    let at = self.base + (from + k) as u64;
                    self.binary_at = Some(at);
                    match binary {
                        Decoded::Skip => return Ok(env.skipped_binary()),
                        Decoded::Walked => {
                            self.part(&text[..from + k])?;
                            break;
                        }
                        Decoded::Explicit => suppress = !full,
                    }
                }
                if suppress {
                    nul_to_nl(&mut text[from..]);
                    cut = cut.max(memrchr(NL, &text).map_or(0, |k| k + 1));
                }
            }
            if cut > 0 {
                if suppress {
                    std::mem::swap(self.sink, &mut hidden);
                }
                let r = self.part(&text[..cut]);
                if suppress {
                    std::mem::swap(self.sink, &mut hidden);
                    hidden.buf.clear();
                }
                r?;
                text.drain(..cut);
            }
            from = text.len();
        }
        let whole = full && self.binary_at.is_some();
        let searched = match self.stopped {
            Some(n) => n,
            None if whole => decoded,
            None => self.binary_at.unwrap_or(self.base),
        };
        let at = self.binary_at;
        let mut hit = self.finish_searched(searched)?;
        if let Some(at) = at
            && hit.lines > 0
            && !o.json
            && !o.quiet
            && o.mode == Mode::Lines
        {
            let from = self.sink.buf.len();
            self.p
                .binary_notice(&mut self.sink.buf, binary == Decoded::Walked, at);
            if o.stats {
                hit.printed += visible_len(&self.sink.buf[from..], env.color);
            }
            self.sink.tick()?;
        }
        Ok(hit)
    }

    /// Searches a decompressed document that had to be collected first.
    pub fn whole(mut self, data: &[u8], binary: Option<Decoded>) -> Res<Hit> {
        let env = self.env;
        let nul = memchr(0, data).map(|k| k as u64);
        match (binary, nul) {
            (Some(Decoded::Walked | Decoded::Skip), Some(_)) => return Ok(env.skipped_binary()),
            (Some(Decoded::Explicit), Some(at)) if env.scans_binary_fully() => {
                self.binary_at = Some(at);
            }
            (Some(Decoded::Explicit), Some(at)) => {
                let mut text = data.to_vec();
                nul_to_nl(&mut text);
                let n = text.len() as u64;
                let h = if env.count(&text, Some(1))? > 0 {
                    env.binary_hit(&self.p, &mut self.sink.buf, at, n)
                } else {
                    env.binary_miss(&self.p, &mut self.sink.buf, n)
                };
                self.sink.tick()?;
                return Ok(h);
            }
            _ => {}
        }
        if !data.is_empty() && !self.exhausted() {
            self.part(data)?;
        }
        self.finish_searched(self.stopped.unwrap_or(data.len() as u64))
    }

    /// Adds the results of a range scanned on another thread.
    pub fn range(&mut self, data: &[u8], found: Found) -> Res<()> {
        match found {
            Found::Lines(l) => self.found(data, l),
            Found::Count(n) => {
                self.lines += n;
                self.base += data.len() as u64;
                Ok(())
            }
        }
    }

    pub fn finish_ranges(mut self, size: u64) -> Res<Hit> {
        self.finish_searched(size)
    }

    /// Continues serially from the unprinted part of a file that turned out to hold a NUL.
    pub fn resume(mut self, mut f: &File, size: u64) -> Res<Hit> {
        use std::io::Seek;
        let mut whole = Vec::with_capacity(size as usize);
        f.rewind().map_err(Fail::Read)?;
        f.read_to_end(&mut whole).map_err(Fail::Read)?;
        let Some(nul) = memchr(0, &whole) else {
            return Err(Fail::Read(std::io::Error::other(
                "file changed while reading",
            )));
        };
        let mut none = std::io::empty();
        let mut input = Input::new(&mut none);
        input.eof = true;
        input.dec = Some(Decoder::sniff(crate::cli::Encoding::None, b"").0);
        let roll = self.roll_for(&input).map(|mut r| {
            r.advance(&whole, 0, nul as u64);
            r.start
        });
        input.head = self.base as usize;
        input.buf = whole;
        let from = nul - self.base as usize;
        let hit = self.at_nul(&mut input, nul as u64, from, roll, Some((f, size)))?;
        match hit {
            Some(h) => Ok(h),
            None => self.drive(input, STEP, Some((f, size))),
        }
    }
}

/// What a NUL byte means in decompressed text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decoded {
    /// A named file still answers whether it matches.
    Explicit,
    /// A walked file ends there.
    Walked,
    /// A compressed standard input is skipped entirely.
    Skip,
}

struct PrintedNul {
    line: usize,
    at: usize,
    is_match: bool,
    /// The first `-B` line owed to the match that prints this line.
    owed: usize,
}

/// Searches standard input.
pub fn stdin(env: Env, carry: &mut Carry, sink: &mut Sink) -> Res<Hit> {
    let mut r = std::io::stdin().lock();
    if env.o.search_zip {
        return crate::zip::stdin(env, &mut r, carry, sink);
    }
    if env.o.multiline {
        return crate::multiline::run(env, b"<stdin>", Origin::Explicit, &mut r, carry, sink);
    }
    Search::new(env, b"<stdin>", Origin::Explicit, carry, sink).run(&mut r, None)
}

/// Searches one file.
pub fn file(env: Env, path: &[u8], origin: Origin, carry: &mut Carry, sink: &mut Sink) -> Res<Hit> {
    let os_path = crate::os::path(path);
    if env.o.search_zip
        && let Some(h) = crate::zip::file(env, path, origin, carry, sink)?
    {
        return Ok(h);
    }
    let mut f = File::open(os_path).map_err(Fail::Read)?;
    let meta = f.metadata().map_err(Fail::Read)?;
    if env.budget_spent() && !env.o.multiline {
        return Ok(Hit::default());
    }
    if env.o.multiline {
        return crate::multiline::run(env, path, origin, &mut f, carry, sink);
    }
    let handle = f.try_clone().map_err(Fail::Read)?;
    let known = meta.is_file().then_some((&handle, meta.len()));
    let search = Search::new(env, path, origin, carry, sink);
    if let Some((_, n)) = known
        && crate::parallel::worth_it(&env, origin, n)
    {
        return crate::parallel::run(search, &handle, n);
    }
    search.run(&mut f, known)
}
