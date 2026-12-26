//! Output formats: human lines with prefixes and colours, `--vimgrep`, `-o`, JSON records, counts,
//! notices and statistics.
use crate::cli::{Color, Options, Style};
use crate::engine::{Engine, Span};
use std::fmt::Write as _;

const RESET: &[u8] = b"\x1b[0m";

/// Everything needed to print lines of one file.
pub struct Printer<'a> {
    pub o: &'a Options,
    pub e: &'a Engine,
    pub color: bool,
    /// The path as displayed.
    pub path: Vec<u8>,
    /// The path as opened, which JSON records name.
    pub raw_path: &'a [u8],
}

pub fn number(out: &mut Vec<u8>, n: u64) {
    let mut buf = [0u8; 20];
    let (mut i, mut n) = (20, n);
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

fn color_code(out: &mut Vec<u8>, c: Color, fg: bool, intense: bool) {
    let mut s = String::from("\x1b[");
    let _ = match (c, intense) {
        (Color::Ansi(n), false) => write!(s, "{}{n}m", if fg { 3 } else { 4 }),
        (Color::Ansi(n), true) => write!(s, "{}8;5;{}m", if fg { 3 } else { 4 }, n + 8),
        (Color::Ansi256(n), _) => write!(s, "{}8;5;{n}m", if fg { 3 } else { 4 }),
        (Color::Rgb(r, g, b), _) => write!(s, "{}8;2;{r};{g};{b}m", if fg { 3 } else { 4 }),
    };
    out.extend_from_slice(s.as_bytes());
}

fn open(out: &mut Vec<u8>, s: &Style) {
    out.extend_from_slice(RESET);
    for (on, code) in [
        (s.bold, b"\x1b[1m"),
        (s.italic, b"\x1b[3m"),
        (s.underline, b"\x1b[4m"),
    ] {
        if on {
            out.extend_from_slice(code);
        }
    }
    if let Some(c) = s.fg {
        color_code(out, c, true, s.intense);
    }
    if let Some(c) = s.bg {
        color_code(out, c, false, s.intense);
    }
}

/// Length of `data` without SGR colour sequences.
pub fn visible_len(data: &[u8], color: bool) -> u64 {
    if !color {
        return data.len() as u64;
    }
    let (mut n, mut i) = (0, 0);
    while i < data.len() {
        if data[i] == 0x1b && data.get(i + 1) == Some(&b'[') {
            let k = data[i + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';')
                .count();
            if data.get(i + 2 + k) == Some(&b'm') {
                i += k + 3;
                continue;
            }
        }
        n += 1;
        i += 1;
    }
    n
}

fn is_ws(b: u8) -> bool {
    b == b' ' || (9..=13).contains(&b)
}

fn trim_start(v: &[u8]) -> &[u8] {
    &v[v.iter().take_while(|b| is_ws(**b)).count()..]
}

fn shift(spans: &[Span], cut: usize) -> Vec<Span> {
    spans
        .iter()
        .map(|s| (s.0.saturating_sub(cut), s.1.saturating_sub(cut)))
        .collect()
}

/// The byte offset after at most `max` characters.
fn preview_cut(body: &[u8], max: usize) -> usize {
    let mut pos = 0;
    for _ in 0..max {
        if pos >= body.len() {
            break;
        }
        pos += crate::regex::backtrack::decode(body, pos).map_or(1, |d| d.1);
    }
    pos.min(body.len())
}

/// Applies `--path-separator`.
pub fn shown_path(path: &[u8], o: &Options) -> Vec<u8> {
    match o.path_separator {
        None => path.to_vec(),
        Some(s) => path
            .iter()
            .map(|b| if *b == b'/' { s } else { *b })
            .collect(),
    }
}

impl<'a> Printer<'a> {
    pub fn new(path: &'a [u8], o: &'a Options, e: &'a Engine, color: bool) -> Printer<'a> {
        Printer {
            o,
            e,
            color,
            path: shown_path(path, o),
            raw_path: path,
        }
    }

    fn match_color(&self) -> bool {
        self.color && !self.o.styles.matched.is_plain()
    }

    /// The byte that ends a printed record.
    pub fn term(&self) -> u8 {
        if self.o.null_data { 0 } else { b'\n' }
    }

    pub fn line_term(&self, out: &mut Vec<u8>) {
        if self.o.crlf {
            out.push(b'\r');
        }
        out.push(self.term());
    }

    fn finish_line(&self, out: &mut Vec<u8>, text: &[u8]) {
        if text.last() != Some(&self.term()) {
            self.line_term(out);
        }
    }

    /// Length of `text` without its terminator.
    pub fn body_len(&self, text: &[u8]) -> usize {
        let mut n = text.len();
        if n > 0 && text[n - 1] == self.term() {
            n -= 1;
        }
        if self.o.crlf && n > 0 && text[n - 1] == b'\r' {
            n -= 1;
        }
        n
    }

    fn paint(&self, out: &mut Vec<u8>, text: &[u8]) {
        if self.match_color() && !text.is_empty() {
            open(out, &self.o.styles.matched);
            out.extend_from_slice(text);
            out.extend_from_slice(RESET);
        } else {
            out.extend_from_slice(text);
        }
    }

    pub fn styled_path(&self, out: &mut Vec<u8>) {
        let link = self.color && self.o.hyperlink;
        if link {
            out.extend_from_slice(b"\x1b]8;;file://");
            for &b in &self.path {
                if b.is_ascii_alphanumeric() || b"/:-._~".contains(&b) {
                    out.push(b);
                } else {
                    out.extend_from_slice(format!("%{b:02X}").as_bytes());
                }
            }
            out.extend_from_slice(b"\x1b\\");
        }
        if self.color {
            open(out, &self.o.styles.path);
        }
        out.extend_from_slice(&self.path);
        if self.color {
            out.extend_from_slice(RESET);
        }
        if link {
            out.extend_from_slice(b"\x1b]8;;\x1b\\");
        }
    }

    pub fn heading(&self, out: &mut Vec<u8>, first: bool) {
        if !first {
            out.push(self.term());
        }
        if self.o.show_name() {
            self.styled_path(out);
            if self.o.null_sep {
                out.push(0);
            } else {
                self.line_term(out);
            }
        }
    }

    pub fn group_sep(&self, out: &mut Vec<u8>) {
        if let Some(s) = &self.o.group_sep {
            out.extend_from_slice(s.as_bytes());
            self.line_term(out);
        }
    }

    fn list_term(&self, out: &mut Vec<u8>) {
        if self.o.mode == crate::cli::Mode::Files {
            out.push(b'\n');
        } else if self.o.null_data {
            out.push(0);
        } else {
            self.line_term(out);
        }
    }

    pub fn path_line(&self, out: &mut Vec<u8>) {
        self.styled_path(out);
        if self.o.null_sep {
            out.push(0);
        } else {
            self.list_term(out);
        }
    }

    pub fn count_line(&self, out: &mut Vec<u8>, n: u64) {
        if self.o.show_name() {
            self.styled_path(out);
            out.push(if self.o.null_sep { 0 } else { b':' });
        }
        number(out, n);
        self.list_term(out);
    }

    pub fn binary_notice(&self, out: &mut Vec<u8>, stopped: bool, at: u64) {
        if self.o.show_name() {
            self.styled_path(out);
            out.extend_from_slice(b": ");
        }
        let what = if stopped {
            "WARNING: stopped searching binary file after match"
        } else {
            "binary file matches"
        };
        out.extend_from_slice(
            format!("{what} (found \"\\0\" byte around offset {at})\n").as_bytes(),
        );
    }

    pub fn prefix(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        col: Option<usize>,
        offset: u64,
        matched: bool,
    ) {
        let o = self.o;
        let sep = if matched {
            &o.match_sep
        } else {
            &o.context_sep
        };
        self.prefix_with(out, line, col, offset, sep);
    }

    fn prefix_with(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        col: Option<usize>,
        offset: u64,
        sep: &[u8],
    ) {
        let o = self.o;
        if o.show_name() && !o.use_heading() {
            self.styled_path(out);
            if o.null_sep {
                out.push(0);
            } else {
                out.extend_from_slice(sep);
            }
        }
        let mut field = |style: &Style, n: u64| {
            if self.color {
                open(out, style);
            }
            number(out, n);
            if self.color {
                out.extend_from_slice(RESET);
            }
            out.extend_from_slice(sep);
        };
        if o.show_line_number() {
            field(&o.styles.line, line);
        }
        if let (true, Some(c)) = (o.show_column(), col) {
            field(&o.styles.column, c as u64);
        }
        if o.byte_offset {
            field(&o.styles.column, offset);
        }
    }

    fn omitted(&self, out: &mut Vec<u8>, matched: bool, spans: usize) {
        let s = match (matched, spans) {
            (false, _) => "[Omitted long context line]".to_string(),
            (true, 0) => "[Omitted long matching line]".to_string(),
            (true, n) => format!("[Omitted long line with {n} matches]"),
        };
        out.extend_from_slice(s.as_bytes());
        self.line_term(out);
    }

    fn preview(&self, out: &mut Vec<u8>, body: &[u8], spans: &[Span], matched: bool, max: usize) {
        let cut = preview_cut(body, max);
        let head = &body[..cut];
        if !matched || spans.is_empty() {
            out.extend_from_slice(head);
            out.extend_from_slice(b" [... omitted end of long line]");
            self.line_term(out);
            return;
        }
        let clipped: Vec<Span> = spans
            .iter()
            .filter(|s| s.0 < cut)
            .map(|s| (s.0, s.1.min(cut)))
            .collect();
        self.highlighted(out, head, &merge(&clipped));
        let rest = spans.len() - clipped.len();
        let s = if rest == 1 { "match" } else { "matches" };
        out.extend_from_slice(format!(" [... {rest} more {s}]").as_bytes());
        self.line_term(out);
    }

    fn highlighted(&self, out: &mut Vec<u8>, body: &[u8], spans: &[Span]) {
        if !self.match_color() {
            out.extend_from_slice(body);
            return;
        }
        let mut at = 0;
        for s in spans {
            out.extend_from_slice(&body[at..s.0.max(at)]);
            self.paint(out, &body[s.0.max(at)..s.1]);
            at = s.1;
        }
        out.extend_from_slice(&body[at..]);
    }

    /// The line after `-r`, and where each replacement landed.
    pub fn replaced(&self, tpl: &str, body: &[u8], spans: &[Span]) -> (Vec<u8>, Vec<Span>) {
        let mut out = Vec::with_capacity(body.len() + tpl.len());
        let mut landed = Vec::with_capacity(spans.len());
        let mut at = 0;
        for s in spans {
            if s.0 > at {
                out.extend_from_slice(&body[at..s.0]);
            }
            let from = out.len();
            self.e.expand(tpl, body, *s, &mut out);
            landed.push((from, out.len()));
            at = s.1;
        }
        out.extend_from_slice(&body[at.min(body.len())..]);
        (out, landed)
    }

    /// Prints a line's text, applying `--trim`, `-r`, `-M` and colours.
    pub fn body(
        &self,
        out: &mut Vec<u8>,
        text: &[u8],
        spans: &[Span],
        matched: bool,
        replace: Option<&str>,
    ) {
        let o = self.o;
        if let (Some(tpl), false) = (replace, spans.is_empty()) {
            let n = self.body_len(text);
            let suffix = &text[n..];
            let (line, mut landed) = self.replaced(tpl, &text[..n], spans);
            let mut line = &line[..];
            if o.trim {
                let t = trim_start(line);
                landed = shift(&landed, line.len() - t.len());
                line = t;
            }
            if let Some(max) = o.max_columns
                && line.len() + suffix.len() > max
            {
                if o.max_columns_preview {
                    self.preview(out, line, &landed, matched, max);
                } else {
                    self.omitted(out, matched, spans.len());
                }
                return;
            }
            if o.trim || o.max_columns.is_some() {
                self.highlighted(out, line, &landed);
            } else {
                self.highlighted(out, line, &merge(&landed));
            }
            out.extend_from_slice(suffix);
            self.finish_line(out, suffix);
            return;
        }
        let trimmed;
        let (mut text, mut spans) = (text, spans);
        if o.trim {
            let n = self.body_len(text);
            let cut = n - trim_start(&text[..n]).len();
            trimmed = shift(spans, cut);
            (text, spans) = (&text[cut..], &trimmed);
        }
        if let Some(max) = o.max_columns
            && text.len() > max
        {
            if o.max_columns_preview {
                self.preview(out, &text[..self.body_len(text)], spans, matched, max);
            } else {
                self.omitted(out, matched, spans.len());
            }
            return;
        }
        let highlight = self.color && matched && !o.styles.highlight.is_plain();
        if !highlight {
            self.highlighted(out, text, &merge(spans));
            self.finish_line(out, text);
            return;
        }
        let end = self.body_len(text);
        open(out, &o.styles.highlight);
        let mut at = 0;
        if self.match_color() {
            let inside: Vec<Span> = spans.iter().copied().filter(|s| s.1 <= end).collect();
            for s in merge(&inside) {
                out.extend_from_slice(&text[at..s.0]);
                open(out, &o.styles.matched);
                out.extend_from_slice(&text[s.0..s.1]);
                open(out, &o.styles.highlight);
                at = s.1;
            }
        }
        out.extend_from_slice(&text[at..end]);
        out.extend_from_slice(RESET);
        out.extend_from_slice(&text[end..]);
        self.finish_line(out, text);
    }

    /// One piece of a match under `-o`, limited by `-M`.
    pub fn piece(&self, out: &mut Vec<u8>, text: &[u8]) {
        let text = if self.o.trim { trim_start(text) } else { text };
        match self.o.max_columns {
            Some(max) if text.len() > max => {
                if self.o.max_columns_preview {
                    self.paint(out, &text[..preview_cut(text, max)]);
                    out.extend_from_slice(b" [... 0 more matches]");
                } else {
                    out.extend_from_slice(b"[Omitted long matching line]");
                }
            }
            _ => self.paint(out, text),
        }
        self.line_term(out);
    }

    fn only_matching(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        offset: u64,
        text: &[u8],
        spans: &[Span],
        matched: bool,
    ) {
        if spans.is_empty() {
            self.prefix(out, line, None, offset, matched);
            self.body(out, text, spans, matched, None);
            return;
        }
        let body = &text[..self.body_len(text)];
        match &self.o.replace {
            Some(tpl) => {
                let (new, landed) = self.replaced(tpl, body, spans);
                for (lo, hi) in landed {
                    self.prefix(out, line, Some(lo + 1), offset + lo as u64, matched);
                    self.piece(out, &new[lo..hi]);
                }
            }
            None => {
                for &(lo, hi) in spans {
                    self.prefix(out, line, Some(lo + 1), offset + lo as u64, matched);
                    self.piece(out, &text[lo..hi]);
                }
            }
        }
    }

    fn vimgrep(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        offset: u64,
        text: &[u8],
        spans: &[Span],
        matched: bool,
    ) {
        let o = self.o;
        if spans.is_empty() {
            self.prefix(out, line, None, offset, matched);
            self.body(out, text, spans, matched, o.replace.as_deref());
            return;
        }
        let n = self.body_len(text);
        let (new, landed);
        let (row, spans) = match &o.replace {
            Some(tpl) => {
                let (mut r, l) = self.replaced(tpl, &text[..n], spans);
                r.extend_from_slice(&text[n..]);
                (new, landed) = (r, l);
                (&new[..], &landed[..])
            }
            None => (text, spans),
        };
        let cut = if o.trim {
            let b = self.body_len(row);
            b - trim_start(&row[..b]).len()
        } else {
            0
        };
        let long = o.max_columns.filter(|m| row.len() - cut > *m);
        for s in spans {
            self.prefix(out, line, Some(s.0 + 1), offset + s.0 as u64, matched);
            match long {
                Some(max) if o.max_columns_preview => {
                    let row = &row[cut..];
                    let body = &row[..self.body_len(row)];
                    self.preview(out, body, &shift(spans, cut), matched, max);
                }
                Some(_) => self.omitted(out, matched, spans.len()),
                None if o.replace.is_some() => {
                    let row = &row[cut..];
                    self.highlighted(out, row, &shift(&[*s], cut));
                    self.finish_line(out, &text[n..]);
                }
                None => self.body(out, text, &[*s], matched, None),
            }
        }
    }

    /// Prints one line in the selected human format. `matched` picks the separators.
    pub fn line(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        offset: u64,
        text: &[u8],
        spans: &[Span],
        matched: bool,
    ) {
        if self.o.only_matching {
            self.only_matching(out, line, offset, text, spans, matched);
        } else if self.o.vimgrep {
            self.vimgrep(out, line, offset, text, spans, matched);
        } else {
            let col = spans.first().map(|s| s.0 + 1);
            self.prefix(out, line, col, offset, matched);
            self.body(out, text, spans, matched, self.o.replace.as_deref());
        }
    }

    pub fn json_begin(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"{\"type\":\"begin\",\"data\":{\"path\":");
        json_data(out, self.raw_path);
        out.extend_from_slice(b"}}\n");
    }

    /// One `match` or `context` record. `whole` keeps a multiline block's newlines matchable.
    #[allow(clippy::too_many_arguments)]
    pub fn json_line(
        &self,
        out: &mut Vec<u8>,
        line: u64,
        offset: u64,
        text: &[u8],
        spans: &[Span],
        matched: bool,
        whole: bool,
    ) {
        out.extend_from_slice(b"{\"type\":\"");
        out.extend_from_slice(if matched { b"match" } else { b"context" });
        out.extend_from_slice(b"\",\"data\":{\"path\":");
        json_data(out, self.raw_path);
        out.extend_from_slice(b",\"lines\":");
        json_data(out, text);
        out.extend_from_slice(b",\"line_number\":");
        if self.o.show_line_number() {
            number(out, line);
        } else {
            out.extend_from_slice(b"null");
        }
        out.extend_from_slice(b",\"absolute_offset\":");
        number(out, offset);
        out.extend_from_slice(b",\"submatches\":[");
        let body = match text.last() {
            Some(b'\n') if !whole => &text[..text.len() - 1],
            _ => text,
        };
        for (k, s) in spans.iter().enumerate() {
            if k > 0 {
                out.push(b',');
            }
            out.extend_from_slice(b"{\"match\":");
            json_data(out, &text[s.0..s.1]);
            if let Some(tpl) = &self.o.replace {
                let mut r = vec![];
                self.e.expand(tpl, body, *s, &mut r);
                out.extend_from_slice(b",\"replacement\":");
                json_data(out, &r);
            }
            out.extend_from_slice(b",\"start\":");
            number(out, s.0 as u64);
            out.extend_from_slice(b",\"end\":");
            number(out, s.1 as u64);
            out.push(b'}');
        }
        out.extend_from_slice(b"]}}\n");
    }

    pub fn json_end(&self, out: &mut Vec<u8>, h: &Hit, binary: Option<u64>, with_match: bool) {
        out.extend_from_slice(b"{\"type\":\"end\",\"data\":{\"path\":");
        json_data(out, self.raw_path);
        out.extend_from_slice(b",\"binary_offset\":");
        match binary {
            Some(n) => number(out, n),
            None => out.extend_from_slice(b"null"),
        }
        let s = format!(
            ",\"stats\":{{\"elapsed\":{{\"secs\":{},\"nanos\":{},\"human\":\"{}s\"}},\"searches\":1,\
             \"searches_with_match\":{},\"bytes_searched\":{},\"bytes_printed\":{},\
             \"matched_lines\":{},\"matches\":{}}}}}}}\n",
            h.elapsed / 1_000_000_000,
            h.elapsed % 1_000_000_000,
            seconds(h.elapsed),
            u8::from(with_match),
            h.searched,
            h.printed,
            h.lines,
            h.matches,
        );
        out.extend_from_slice(s.as_bytes());
    }
}

/// Joins spans that touch, so one colour run covers them.
fn merge(spans: &[Span]) -> Vec<Span> {
    let mut out: Vec<Span> = vec![];
    for s in spans.iter().filter(|s| s.1 > s.0) {
        match out.last_mut() {
            Some(l) if l.1 == s.0 => l.1 = s.1,
            _ => out.push(*s),
        }
    }
    out
}

/// What searching one file found.
#[derive(Clone, Copy, Default, Debug)]
pub struct Hit {
    pub matched: bool,
    pub lines: u64,
    pub matches: u64,
    pub searched: u64,
    pub printed: u64,
    pub elapsed: u64,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Totals {
    pub searches: u64,
    pub files: u64,
    pub sum: Hit,
}

impl Totals {
    pub fn add(&mut self, h: &Hit) {
        self.searches += 1;
        self.files += u64::from(h.lines > 0);
        self.sum.matched |= h.matched;
        self.sum.lines += h.lines;
        self.sum.matches += h.matches;
        self.sum.searched += h.searched;
        self.sum.printed += h.printed;
        self.sum.elapsed += h.elapsed;
    }

    pub fn merge(&mut self, t: &Totals) {
        let (searches, files) = (self.searches + t.searches, self.files + t.files);
        self.add(&t.sum);
        (self.searches, self.files) = (searches, files);
    }

    /// The closing JSON record or `--stats` block.
    pub fn summary(&self, o: &Options, total: u64, out: &mut Vec<u8>) {
        let s = &self.sum;
        let dur = |n: u64| {
            format!(
                "{{\"human\":\"{}s\",\"nanos\":{},\"secs\":{}}}",
                seconds(n),
                n % 1_000_000_000,
                n / 1_000_000_000
            )
        };
        let text = if o.json {
            format!(
                "{{\"data\":{{\"elapsed_total\":{},\"stats\":{{\"bytes_printed\":{},\
                 \"bytes_searched\":{},\"elapsed\":{},\"matched_lines\":{},\"matches\":{},\
                 \"searches\":{},\"searches_with_match\":{}}}}},\"type\":\"summary\"}}\n",
                dur(total),
                s.printed,
                s.searched,
                dur(s.elapsed),
                s.lines,
                s.matches,
                self.searches,
                self.files
            )
        } else if o.stats && o.mode != crate::cli::Mode::Files {
            format!(
                "\n{} matches\n{} matched lines\n{} files contained matches\n{} files searched\n\
                 {} bytes printed\n{} bytes searched\n{} seconds spent searching\n\
                 {} seconds total\n",
                s.matches,
                s.lines,
                self.files,
                self.searches,
                s.printed,
                s.searched,
                seconds(s.elapsed),
                seconds(total)
            )
        } else {
            return;
        };
        out.extend_from_slice(text.as_bytes());
    }
}

fn seconds(ns: u64) -> String {
    let us = (ns + 500) / 1000;
    format!("{}.{:06}", us / 1_000_000, us % 1_000_000)
}

/// `{"text":...}` for UTF-8, `{"bytes":...}` in base64 for anything else.
pub fn json_data(out: &mut Vec<u8>, data: &[u8]) {
    if std::str::from_utf8(data).is_err() {
        out.extend_from_slice(b"{\"bytes\":\"");
        base64(out, data);
        out.extend_from_slice(b"\"}");
        return;
    }
    out.extend_from_slice(b"{\"text\":\"");
    let mut from = 0;
    for (i, &b) in data.iter().enumerate() {
        let esc: &[u8] = match b {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            b'\n' => b"\\n",
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            8 => b"\\b",
            12 => b"\\f",
            0..32 => b"",
            _ => continue,
        };
        out.extend_from_slice(&data[from..i]);
        from = i + 1;
        if esc.is_empty() {
            out.extend_from_slice(format!("\\u{b:04x}").as_bytes());
        } else {
            out.extend_from_slice(esc);
        }
    }
    out.extend_from_slice(&data[from..]);
    out.extend_from_slice(b"\"}");
}

fn base64(out: &mut Vec<u8>, data: &[u8]) {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for c in data.chunks(3) {
        let n = c
            .iter()
            .chain([&0, &0])
            .take(3)
            .fold(0u32, |n, b| n << 8 | u32::from(*b));
        for k in 0..4 {
            out.push(if k <= c.len() {
                A[(n >> (18 - 6 * k) & 63) as usize]
            } else {
                b'='
            });
        }
    }
}
