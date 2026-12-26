//! The render engine: turns the bytes of one input into the exact rows a terminal or a pipe
//! receives.
//!
//! Every escape is built once per file. Neighbouring tokens with the same color share one
//! escape, and a foreground color stays open across spaces and tabs, which have no pixels.
//! Every physical row still ends SGR-balanced.
use crate::ansi::{self, Pending};
use crate::buf::Buf;
use crate::detect::{is_binary_chunk, is_utf16_bom};
use crate::lex::{lex_line, scan_state_only};
use crate::lut::{decode_utf8, find_byte, is_ascii_printable};
use crate::sink::{Sink, SinkErr};
use crate::theme::*;
use crate::types::*;
use crate::width::char_width;

mod parallel;

const FLUSH: usize = 65_536;
/// No color is open.
const NONE: usize = 255;
const RESET: &[u8] = b"\x1b[0m";
const RULE: &str = "─";

/// Columns before the grid border (0 when the panel is off) and the columns left for content.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct PanelGeom {
    width: usize,
    number_width: usize,
    content: usize,
    grid: bool,
    changes: bool,
}

/// No decoration, color, rewriting or selection: the raw bytes can go straight to the sink.
pub fn can_passthrough(o: &RenderOpts, ranges: &[LineRange], hl: &[LineRange]) -> bool {
    !(o.color_enabled
        || o.deco_enabled
        || o.show_all
        || o.tabs != 0
        || o.squeeze_blank
        || o.diff_only
        || !ranges.is_empty()
        || !hl.is_empty()
        || wrap_enabled(o)
        || strip_on(o))
}

/// `character` wraps a row the renderer owns: on a terminal, colored or decorated. `auto` also
/// needs decorations, and a terminal or a grid.
fn wrap_enabled(o: &RenderOpts) -> bool {
    match o.wrap {
        WrapMode::Never => false,
        WrapMode::Character => o.color_enabled || o.deco_enabled || o.is_tty,
        WrapMode::Auto => o.deco_enabled && (o.is_tty || o.style.grid),
    }
}

fn strip_on(o: &RenderOpts) -> bool {
    match o.strip_ansi {
        When::Always => true,
        When::Never => false,
        When::Auto => o.lang != Lang::Plaintext,
    }
}

/// Whole bytes below 1000, then one decimal of KB, MB or GB, rounded half up.
fn format_file_size(size: u64) -> String {
    let (unit, name) = match size {
        0..1000 => return format!("{size} B"),
        1000..=1_048_576 => (1000, "KB"),
        1_048_577..=1_073_741_824 => (1_000_000, "MB"),
        _ => (1_000_000_000, "GB"),
    };
    let step = unit / 10;
    let tenths = size / step + u64::from(size % step >= step / 2);
    format!("{}.{} {name}", tenths / 10, tenths % 10)
}

/// Sorted, disjoint line ranges with a cursor, so a query per line stays O(1).
struct Ranges {
    list: Vec<LineRange>,
    cursor: usize,
}

impl Ranges {
    fn new(ranges: &[LineRange]) -> Self {
        let mut all: Vec<LineRange> = ranges
            .iter()
            .map(|r| LineRange {
                start: r.start.max(1),
                end: if r.end == 0 { usize::MAX } else { r.end },
            })
            .collect();
        all.sort_by_key(|r| (r.start, r.end));
        let mut list: Vec<LineRange> = Vec::with_capacity(all.len());
        for r in all {
            match list.last_mut() {
                Some(l) if r.start <= l.end.saturating_add(1) => l.end = l.end.max(r.end),
                _ => list.push(r),
            }
        }
        Ranges { list, cursor: 0 }
    }

    /// `line` must not decrease between calls.
    fn hit(&mut self, line: usize) -> bool {
        while self.list.get(self.cursor).is_some_and(|r| line > r.end) {
            self.cursor += 1;
        }
        self.list.get(self.cursor).is_some_and(|r| line >= r.start)
    }

    fn first(&self) -> usize {
        self.list.first().map_or(1, |r| r.start)
    }

    fn last(&self) -> usize {
        self.list.last().map_or(usize::MAX, |r| r.end)
    }
}

/// Highest line number, counting an unterminated last row.
fn line_count(data: &[u8]) -> usize {
    match data.last() {
        None => 0,
        Some(b'\n') => count_newlines(data),
        Some(_) => count_newlines(data) + 1,
    }
}

fn count_newlines(data: &[u8]) -> usize {
    // Byte-wide counters vectorize; 255 is the most a chunk can add without overflow.
    data.chunks(255)
        .map(|c| c.iter().map(|b| u8::from(*b == b'\n')).sum::<u8>() as usize)
        .sum()
}

/// Each changed line widened by `context` on both sides, clamped to the file.
fn diff_ranges(changes: &[ChangeKind], context: usize, lines: usize) -> Vec<LineRange> {
    changes
        .iter()
        .enumerate()
        .filter(|(line, kind)| **kind != ChangeKind::None && *line <= lines)
        .map(|(line, _)| LineRange {
            start: line.saturating_sub(context).max(1),
            end: line.saturating_add(context).min(lines),
        })
        .collect()
}

fn panel_geom(o: &RenderOpts, changes: &[ChangeKind], data: &[u8], last: usize) -> PanelGeom {
    let narrow = o.term_width < 12 && (o.style.numbers || o.style.grid);
    if !o.deco_enabled || narrow {
        return PanelGeom {
            width: 0,
            number_width: 0,
            content: o.term_width,
            grid: false,
            changes: false,
        };
    }
    let mut number_width = 0;
    if o.style.numbers {
        number_width = 4;
        // Five or more digits widen the whole column up front. A byte per row is the lower
        // bound, so a short file or range need not be counted.
        if data.len() >= 10_000 && last >= 10_000 {
            let last = last.min(line_count(data));
            if last >= 10_000 {
                number_width = last.to_string().len();
            }
        }
    }
    let has_changes = o.style.changes && !changes.is_empty();
    let mut width = 0;
    if number_width > 0 {
        width += number_width + 1;
    }
    if has_changes {
        width += 2;
    }
    let cols = if o.style.grid && width > 0 {
        width + 2
    } else {
        width
    };
    PanelGeom {
        width,
        number_width,
        content: o.term_width.saturating_sub(cols),
        grid: o.style.grid,
        changes: has_changes,
    }
}

/// Ready-made bytes with room behind them, which `Buf::put` copies in one move.
#[derive(Default)]
struct Piece {
    bytes: Vec<u8>,
    len: usize,
}

impl Piece {
    fn new(mut bytes: Vec<u8>) -> Self {
        let len = bytes.len();
        bytes.resize(len + 32, 0);
        Piece { bytes, len }
    }

    #[inline(always)]
    fn put(&self, out: &mut Buf) {
        out.put(&self.bytes, 0, self.len);
    }
}

/// The parts of a row's panel that never change within a file.
struct Panel {
    open: Piece,
    /// Between the number or marker and the content.
    mid: Piece,
    /// The whole panel of a wrapped continuation row, and of header rows.
    cont: Vec<u8>,
    /// Change markers, indexed by `ChangeKind`.
    markers: [Vec<u8>; 5],
}

impl Panel {
    fn new(o: &RenderOpts, geom: &PanelGeom) -> Self {
        let color = o.color_enabled;
        let mut p = Panel {
            open: Piece::default(),
            mid: Piece::default(),
            cont: Vec::new(),
            markers: Default::default(),
        };
        if geom.width == 0 {
            return p;
        }
        p.cont.resize(geom.width, b' ');
        let mut mid = Vec::new();
        if color {
            p.open = Piece::new(o.sgr.line_number.clone());
            mid.extend_from_slice(RESET);
        }
        if geom.grid {
            let mut bar = Vec::new();
            if color {
                bar.extend_from_slice(&o.sgr.gutter);
            }
            bar.extend_from_slice("│".as_bytes());
            if color {
                bar.extend_from_slice(RESET);
            }
            bar.push(b' ');
            mid.extend_from_slice(&bar);
            p.cont.extend_from_slice(&bar);
        }
        p.mid = Piece::new(mid);
        let marks = [
            (" ", o.theme.gutter),
            ("+", o.theme.git_add()),
            ("~", o.theme.git_mod),
            ("_", o.theme.git_del()),
            ("‾", o.theme.git_del()),
        ];
        for (out, (mark, c)) in p.markers.iter_mut().zip(marks) {
            if color {
                push_sgr_color(out, c, o.color_depth);
            }
            out.extend_from_slice(mark.as_bytes());
            out.push(b' ');
            if color {
                push_sgr_reset(out);
            }
        }
        p
    }

    #[inline]
    fn push(&self, out: &mut Buf, geom: &PanelGeom, line_no: usize, changes: &[ChangeKind]) {
        if geom.width == 0 {
            return;
        }
        self.open.put(out);
        if geom.number_width > 0 {
            push_line_no(out, line_no, geom.number_width);
        }
        if geom.changes {
            let kind = changes.get(line_no).copied().unwrap_or(ChangeKind::None);
            out.push(&self.markers[kind as usize]);
        }
        self.mid.put(out);
    }
}

#[inline]
fn push_line_no(out: &mut Buf, mut n: usize, width: usize) {
    // The number ends at 31 with its space; the rest is room for the copy.
    let mut digits = [b' '; 64];
    let mut at = 31;
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.put(&digits, at.min(31 - width), 32);
}

/// Paints the tokens of an unwrapped row as the lexer finds them.
struct Direct<'a> {
    sgr: &'a ThemeSgr,
    out: &'a mut Buf,
    src: &'a [u8],
    /// The token being extended: tokens of one kind are painted together.
    start: usize,
    end: usize,
    kind: TokenKind,
    open: usize,
}

impl Direct<'_> {
    #[inline]
    fn paint(&mut self) {
        if self.end > self.start {
            self.open = paint_run(
                self.sgr,
                self.out,
                self.src,
                (self.start, self.end),
                self.kind as usize,
                self.open,
            );
        }
    }
}

impl Tokens for Direct<'_> {
    const LIVE: bool = true;

    #[inline]
    fn push(&mut self, end: usize, kind: TokenKind) {
        if end <= self.end {
            return;
        }
        if kind != self.kind {
            self.paint();
            self.start = self.end;
            self.kind = kind;
        }
        self.end = end;
    }
}

/// Whether plain text `run` can keep color `open`: spacing shows only an underline.
#[inline(always)]
fn invisible(sgr: &ThemeSgr, run: &[u8], open: usize) -> bool {
    open != NONE && !sgr.has_underline(open) && run.iter().all(|b| matches!(b, b' ' | b'\t'))
}

/// Switch the open color from `open` to `kind` (0 is plain).
#[inline(always)]
fn switch(sgr: &ThemeSgr, out: &mut Buf, open: usize, kind: usize) -> usize {
    if open != NONE && sgr.color_id[kind] == sgr.color_id[open] {
        return if kind == 0 { 0 } else { open };
    }
    if kind == 0 {
        if open != NONE {
            out.reset();
        }
        return NONE;
    }
    let at = kind << 5;
    out.put(&sgr.bytes, at, at + sgr.len[kind] as usize);
    kind
}

/// Paint `src[from..to]` as one token and return the open color.
#[inline(always)]
fn paint_run(
    sgr: &ThemeSgr,
    out: &mut Buf,
    src: &[u8],
    (from, to): (usize, usize),
    kind: usize,
    mut open: usize,
) -> usize {
    if kind != 0 || !invisible(sgr, &src[from..to], open) {
        open = switch(sgr, out, open, kind);
    }
    out.put(src, from, to);
    open
}

/// Everything about one file that its rows share.
struct Painter<'a> {
    o: &'a RenderOpts<'a>,
    geom: PanelGeom,
    panel: Panel,
    changes: &'a [ChangeKind],
    /// The tab stop used for measuring.
    tab_width: usize,
    /// Raw tabs reach the terminal, so their stops count from the start of the printed row.
    row_start: usize,
    can_wrap: bool,
    /// The input holds escapes that are kept in the output.
    keeps_escapes: bool,
}

impl<'a> Painter<'a> {
    fn new(o: &'a RenderOpts<'a>, geom: PanelGeom, changes: &'a [ChangeKind]) -> Self {
        Painter {
            o,
            geom,
            panel: Panel::new(o, &geom),
            changes,
            tab_width: match (o.tabs, o.show_all) {
                (0, true) => 4,
                (0, false) => 8,
                (n, _) => n,
            },
            row_start: if o.tabs != 0 || o.show_all {
                0
            } else if geom.grid && geom.width > 0 {
                geom.width + 2
            } else {
                geom.width
            },
            can_wrap: wrap_enabled(o) && geom.content >= 4,
            keeps_escapes: false,
        }
    }

    fn caret(&self) -> bool {
        self.o.notation == ShowAllNotation::Caret
    }

    /// Consume one display unit at `i`, `col` columns into its line: its end and its width.
    /// A kept escape sequence has no width and is never split.
    #[inline]
    fn cell(&self, line: &[u8], i: usize, col: usize, tab_width: usize) -> (usize, usize) {
        let show_all = self.o.show_all;
        match line[i] {
            0x20..=0x7E => (i + 1, 1),
            b'\t' => (i + 1, tab_width - col % tab_width),
            b => {
                if !show_all {
                    let end = ansi::sequence_end(line, i);
                    if end > i {
                        return (end, 0);
                    }
                }
                if b < 0x80 {
                    return (i + 1, if show_all && self.caret() { 2 } else { 1 });
                }
                let (c, len) = decode_utf8(line, i);
                (i + len, char_width(c))
            }
        }
    }

    fn width(&self, line: &[u8]) -> usize {
        let (mut i, mut cols) = (0, 0);
        while i < line.len() {
            let (next, w) = self.cell(line, i, self.row_start + cols, self.tab_width);
            cols += w;
            i = next;
        }
        cols
    }

    /// End of the wrap segment from `from`. Zero-width scalars stay with their base character,
    /// and a segment always advances.
    fn wrap_end(&self, line: &[u8], from: usize) -> usize {
        let n = line.len();
        let content = self.geom.content;
        if !self.o.show_all {
            let stop = n.min(from + content);
            // The boundary byte may start a combining mark or an escape.
            if is_ascii_printable(&line[from..n.min(stop + 1)]) {
                return stop;
            }
        }
        let (mut i, mut cols) = (from, 0);
        while i < n {
            let (next, w) = self.cell(line, i, self.row_start + cols, self.tab_width);
            if w > 0 && cols > 0 && cols + w > content {
                break;
            }
            cols += w;
            i = next;
        }
        i
    }

    /// Paint one normalized row, `src[..n]`, wrapped if needed.
    fn row(
        &self,
        out: &mut Buf,
        (src, n): (&[u8], usize),
        spans: &[TokenSpan],
        line_no: usize,
        had_nl: bool,
        hl: bool,
    ) {
        let hl = hl && self.o.color_enabled;
        self.panel.push(out, &self.geom, line_no, self.changes);
        let (mut start, mut span_idx, mut open) = (0, 0, NONE);
        let end = loop {
            let end = if self.can_wrap && n > start {
                self.wrap_end(&src[..n], start)
            } else {
                n
            };
            open = self.segment(out, src, start, end, spans, &mut span_idx, hl, open);
            if end >= n {
                break start;
            }
            if open != NONE {
                out.reset();
            }
            out.byte(b'\n');
            out.push(&self.panel.cont);
            // The next row reopens the color this one closed, after its own panel.
            if open != NONE {
                self.push_token(out, open, hl);
            }
            start = end;
        };
        self.end_row(out, &src[end..n], open, had_nl, hl);
    }

    /// Highlight padding, the closing reset, and the end of the line. `last` is the last
    /// physical row.
    #[inline]
    fn end_row(&self, out: &mut Buf, last: &[u8], open: usize, had_nl: bool, hl: bool) {
        let o = self.o;
        // `-H` pads the last physical row out to the content width.
        let pad = if hl {
            self.geom.content.saturating_sub(self.width(last))
        } else {
            0
        };
        if pad > 0 {
            let mut bg = Vec::new();
            push_sgr_bg(&mut bg, o.theme.highlight_bg, o.color_depth);
            out.push(&bg);
            out.fill(b' ', pad);
        }
        if o.color_enabled && (open != NONE || self.geom.width > 0 || pad > 0) {
            out.reset();
        }
        if had_nl && o.show_all {
            out.push(if self.caret() {
                b"^J"
            } else {
                "␊".as_bytes()
            });
        }
        if had_nl || (o.deco_enabled && o.style.decorates()) {
            out.byte(b'\n');
        }
    }

    /// Lex and paint a row in one pass. Returns `false`, having done nothing, when the row needs
    /// its tokens listed first: wrapped, rewritten or holding escapes.
    #[inline]
    fn row_direct(
        &self,
        out: &mut Buf,
        (src, n): (&[u8], usize),
        lex_src: &[u8],
        lex: &mut LexState,
        line_no: usize,
        had_nl: bool,
    ) -> bool {
        let o = self.o;
        if !o.color_enabled
            || o.show_all
            || self.keeps_escapes
            || n > u32::MAX as usize
            || self.can_wrap && self.wrap_end(&src[..n], 0) < n
            || o.tabs > 0 && src[..n].contains(&b'\t')
        {
            return false;
        }
        self.panel.push(out, &self.geom, line_no, self.changes);
        let mut tokens = Direct {
            sgr: o.sgr,
            out,
            src,
            start: 0,
            end: 0,
            kind: TokenKind::Plain,
            open: NONE,
        };
        lex_line(o.lang, lex_src, lex, &mut tokens);
        tokens.paint();
        let (end, mut open) = (tokens.end, tokens.open);
        // What the lexer did not see, such as a `\r`, is a token of its own.
        if end < n {
            open = paint_run(o.sgr, out, src, (end, n), 0, open);
        }
        self.end_row(out, b"", open, had_nl, false);
        true
    }

    /// Lex one row and paint it.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn lex_row(
        &self,
        out: &mut Buf,
        row: (&[u8], usize),
        lex_src: &[u8],
        (lex, spans): (&mut LexState, &mut Vec<TokenSpan>),
        line_no: usize,
        had_nl: bool,
        hl: bool,
    ) {
        if hl || !self.row_direct(out, row, lex_src, lex, line_no, had_nl) {
            spans.clear();
            if self.o.color_enabled {
                lex_line(self.o.lang, lex_src, lex, spans);
            }
            self.row(out, row, spans, line_no, had_nl, hl);
        }
    }

    #[inline]
    fn push_token(&self, out: &mut Buf, idx: usize, hl: bool) {
        let sgr = self.o.sgr;
        if hl {
            out.push(sgr.hl(idx));
        } else {
            let at = idx << 5;
            out.put(&sgr.bytes, at, at + sgr.len[idx] as usize);
        }
    }

    /// Paint `src[from..to]`, returning the token color left open.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn segment(
        &self,
        out: &mut Buf,
        src: &[u8],
        from: usize,
        to: usize,
        spans: &[TokenSpan],
        span_idx: &mut usize,
        hl: bool,
        open: usize,
    ) -> usize {
        let o = self.o;
        let rewrites = o.show_all || (o.tabs > 0 && src[from..to].contains(&b'\t'));
        if !o.color_enabled {
            if rewrites {
                self.push_content(out, src, from, to, &mut 0);
            } else {
                out.put(src, from, to);
            }
            return NONE;
        }
        if hl || rewrites || self.keeps_escapes {
            self.spans_slow(out, src, from, to, spans, span_idx, hl, open)
        } else {
            self.spans_fast(out, src, from, to, spans, span_idx, open)
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn spans_fast(
        &self,
        out: &mut Buf,
        src: &[u8],
        from: usize,
        to: usize,
        spans: &[TokenSpan],
        span_idx: &mut usize,
        mut open: usize,
    ) -> usize {
        let mut prev = from;
        while let Some(sp) = spans.get(*span_idx) {
            let end = (sp.end as usize).min(to);
            if end > prev {
                open = paint_run(self.o.sgr, out, src, (prev, end), sp.kind as usize, open);
                prev = end;
            }
            if sp.end as usize > to {
                return open;
            }
            *span_idx += 1;
        }
        if prev < to {
            open = paint_run(self.o.sgr, out, src, (prev, to), 0, open);
        }
        open
    }

    /// `spans_fast` for highlighted rows, rewritten bytes, and kept escape sequences.
    #[allow(clippy::too_many_arguments)]
    fn spans_slow(
        &self,
        out: &mut Buf,
        src: &[u8],
        from: usize,
        to: usize,
        spans: &[TokenSpan],
        span_idx: &mut usize,
        hl: bool,
        mut open: usize,
    ) -> usize {
        // A sequence must not be scanned past the segment.
        let src = &src[..to];
        let (mut prev, mut col) = (from, 0);
        let mut run = |out: &mut Buf, a: usize, b: usize, kind: usize, open: usize| {
            let open = if hl {
                if open != kind {
                    self.push_token(out, kind, true);
                }
                kind
            } else if kind == 0 && !self.o.show_all && invisible(self.o.sgr, &src[a..b], open) {
                open
            } else {
                switch(self.o.sgr, out, open, kind)
            };
            self.push_content(out, src, a, b, &mut col);
            open
        };
        // A lexer can split a kept control sequence across tokens. Never insert a color change
        // inside one.
        let mut esc = if self.keeps_escapes && !self.o.show_all {
            ansi::find_control(src, from, to)
        } else {
            to
        };
        while let Some(sp) = spans.get(*span_idx) {
            let send = sp.end as usize;
            if send <= from {
                *span_idx += 1;
                continue;
            }
            let mut end = send.min(to);
            while esc < end {
                let after = ansi::sequence_end(src, esc);
                end = end.max(after);
                esc = ansi::find_control(src, after, to);
            }
            if end > prev {
                open = run(out, prev, end, sp.kind as usize, open);
                prev = end;
            }
            if send <= to {
                *span_idx += 1;
            }
            if send >= to {
                break;
            }
        }
        if prev < to {
            open = run(out, prev, to, 0, open);
        }
        open
    }

    /// Copy `src[from..to]` with tabs expanded, or in `-A` notation. `col` is the column within
    /// the segment.
    fn push_content(&self, out: &mut Buf, src: &[u8], from: usize, to: usize, col: &mut usize) {
        if self.o.show_all {
            return self.push_show_all(out, src, from, to, col);
        }
        if self.o.tabs == 0 {
            out.push(&src[from..to]);
            return;
        }
        let (mut i, mut run) = (from, from);
        while i < to {
            let (next, w) = self.cell(src, i, *col, self.o.tabs);
            if src[i] == b'\t' {
                out.push(&src[run..i]);
                out.fill(b' ', w);
                run = next;
            }
            *col += w;
            i = next;
        }
        if run < to {
            out.push(&src[run..to]);
        }
    }

    fn push_show_all(&self, out: &mut Buf, src: &[u8], from: usize, to: usize, col: &mut usize) {
        let caret = self.caret();
        let mut i = from;
        while i < to {
            let b = src[i];
            i += 1;
            *col += match b {
                b'\t' => {
                    let w = self.tab_width - *col % self.tab_width;
                    if w <= 1 {
                        out.push("↹".as_bytes());
                    } else {
                        out.push("├".as_bytes());
                        out.repeat(RULE.as_bytes(), w - 2);
                        out.push("┤".as_bytes());
                    }
                    w
                }
                0..0x20 | 0x7F => {
                    if caret {
                        out.push(&[b'^', b ^ 0x40]);
                        2
                    } else {
                        // Control pictures; carriage return and DEL follow the same block.
                        let c = if b == 0x7F {
                            0x2421
                        } else {
                            0x2400 + u32::from(b)
                        };
                        push_char(out, c);
                        1
                    }
                }
                b' ' => {
                    out.push("·".as_bytes());
                    1
                }
                0x21..0x7F => {
                    out.byte(b);
                    1
                }
                _ => {
                    let (c, len) = decode_utf8(&src[..to], i - 1);
                    out.push(&src[i - 1..i - 1 + len]);
                    i += len - 1;
                    char_width(c)
                }
            };
        }
    }

    fn push_gutter_color(&self, out: &mut Buf) {
        if self.o.color_enabled {
            out.push(&self.o.sgr.gutter);
        }
    }

    fn end_rule(&self, out: &mut Buf) {
        if self.o.color_enabled {
            out.reset();
        }
        out.byte(b'\n');
    }

    /// A full-width rule with a joint at the panel edge.
    fn rule(&self, out: &mut Buf, joint: &str) {
        let w = self.geom.width;
        self.push_gutter_color(out);
        if w > 0 {
            out.repeat(RULE.as_bytes(), w);
            out.push(joint.as_bytes());
            out.repeat(RULE.as_bytes(), self.o.term_width.saturating_sub(w + 1));
        } else {
            out.repeat(RULE.as_bytes(), self.o.term_width);
        }
        self.end_rule(out);
    }

    fn header_row(&self, out: &mut Buf, label: &str, value: &str, tag: &str, reset_first: bool) {
        let (o, mut row) = (self.o, Vec::new());
        row.extend_from_slice(&self.panel.cont);
        if o.color_enabled {
            push_sgr_color(&mut row, o.theme.header_label(), o.color_depth);
        }
        row.extend_from_slice(label.as_bytes());
        if o.color_enabled {
            let bold = o.theme.header_value().bold();
            if reset_first {
                push_sgr_token(&mut row, bold, o.color_depth);
            } else {
                push_sgr_color(&mut row, bold, o.color_depth);
            }
        }
        row.extend_from_slice(value.as_bytes());
        if o.color_enabled && !tag.is_empty() {
            push_sgr_color(&mut row, o.theme.header_label(), o.color_depth);
        }
        row.extend_from_slice(tag.as_bytes());
        if o.color_enabled {
            push_sgr_reset(&mut row);
        }
        row.push(b'\n');
        out.push(&row);
    }

    fn header(&self, out: &mut Buf, name: &str, tag: &str) {
        if self.o.style.header_filename {
            self.header_row(out, "File: ", name, tag, false);
        }
        if self.o.style.header_filesize
            && let Some(size) = self.o.file_size
        {
            self.header_row(out, "Size: ", &format_file_size(size), "", true);
        }
    }

    /// Everything above the content. Returns `true` when there is no content to print.
    fn head(&self, out: &mut Buf, data: &[u8], name: &str) -> bool {
        let o = self.o;
        if !o.first_file && !o.style.grid {
            if o.style.rule {
                self.push_gutter_color(out);
                out.repeat(RULE.as_bytes(), o.term_width);
                self.end_rule(out);
            } else if o.style.has_header() {
                out.byte(b'\n');
            }
        }
        let binary = !o.show_all && (o.deco_enabled || o.color_enabled) && is_binary_chunk(data);
        if binary || data.is_empty() {
            if o.deco_enabled && o.style.has_header() {
                let tag = if !binary {
                    "   <EMPTY>"
                } else if is_utf16_bom(data) {
                    "   <UTF-16>"
                } else {
                    "   <BINARY>"
                };
                if o.style.grid {
                    self.rule(out, "┬");
                }
                self.header(out, name, tag);
                if o.style.grid {
                    self.rule(out, "┴");
                }
            } else if binary {
                let (on, off): (&str, &str) = if o.color_enabled {
                    ("\x1b[33m", "\x1b[0m")
                } else {
                    ("", "")
                };
                out.push(
                    format!(
                        "{on}[hbat warning]{off}: Binary content from file '{name}' will not be \
                         printed to the terminal (but will be present if the output of 'hbat' is \
                         piped). You can use 'hbat -A' to show the binary file contents.\n"
                    )
                    .as_bytes(),
                );
            }
            return true;
        }
        if o.deco_enabled {
            if o.style.grid {
                self.rule(out, "┬");
            }
            if o.style.has_header() {
                self.header(out, name, "");
                if o.style.grid {
                    self.rule(out, "┼");
                }
            }
        }
        false
    }

    fn footer(&self, out: &mut Buf) {
        if self.o.deco_enabled && self.o.style.grid {
            self.rule(out, "┴");
        }
    }

    /// The `8<` separator between two printed ranges.
    fn snip(&self, out: &mut Buf) {
        let PanelGeom { width, grid, .. } = self.geom;
        let (pad, panel_cols) = match (width, grid) {
            (0, _) => (0, 0),
            (w, true) => (w, w + 2),
            (w, false) => (w - 1, w - 1),
        };
        let rem = self.o.term_width.saturating_sub(panel_cols + 2);
        let left = (rem + 1) / 4;
        let right = rem.saturating_sub(left * 2) / 2;
        self.push_gutter_color(out);
        for k in 0..pad {
            out.byte(if (1..4).contains(&k) { b'.' } else { b' ' });
        }
        if width > 0 && grid {
            out.push("│ ".as_bytes());
        }
        out.repeat("─ ".as_bytes(), left);
        out.push(b"8<");
        out.repeat(" ─".as_bytes(), right);
        self.end_rule(out);
    }
}

fn push_char(out: &mut Buf, c: u32) {
    let c = char::from_u32(c).expect("a control picture");
    out.push(c.encode_utf8(&mut [0; 4]).as_bytes());
}

fn flush(sink: &mut Sink, out: &mut Buf) -> Result<(), SinkErr> {
    sink.write(out.as_slice())?;
    out.clear();
    Ok(())
}

/// Languages whose lexer carries nothing between lines, so unselected lines need no scan.
fn stateless(lang: Lang) -> bool {
    use Lang::*;
    matches!(lang, Plaintext | Json | Dockerfile | Diff | Ini | Zig)
}

/// Skip whole blocks of lines that end before line `target`. Returns the new position.
fn skip_lines(data: &[u8], pos: usize, line_no: &mut usize, target: usize, blood: bool) -> usize {
    let mut done = pos;
    for block in data[pos..].as_chunks::<4096>().0 {
        // In Blood, only a raw string can carry state, and it needs a quote.
        if blood && block.contains(&b'"') {
            break;
        }
        let lines = count_newlines(block);
        if *line_no + lines >= target {
            break;
        }
        // An unfinished line continues in the next block.
        let Some(last) = memchr::memrchr(b'\n', block) else {
            break;
        };
        let start = block.as_ptr() as usize - data.as_ptr() as usize;
        done = start + last + 1;
        *line_no += lines;
    }
    done
}

/// The line selection of one run.
pub struct Selection<'a> {
    pub ranges: &'a [LineRange],
    pub highlight: &'a [LineRange],
    pub changes: &'a [ChangeKind],
}

/// Render one input. Returns whether it wrote anything, for the separator between files.
pub fn render_bytes(
    data: &[u8],
    name: &str,
    o: &RenderOpts,
    sel: &Selection,
    out: &mut Buf,
    spans: &mut Vec<TokenSpan>,
    sink: &mut Sink,
) -> Result<bool, SinkErr> {
    if o.diff_only && (sel.changes.is_empty() || data.is_empty()) {
        return Ok(false);
    }
    if can_passthrough(o, sel.ranges, sel.highlight) {
        sink.write(data)?;
        return Ok(!data.is_empty());
    }
    let mut ranges = Ranges::new(sel.ranges);
    let mut highlight = Ranges::new(sel.highlight);
    let mut diff = Ranges::new(&if o.diff_only {
        diff_ranges(sel.changes, o.diff_context, line_count(data))
    } else {
        Vec::new()
    });
    let (mut first, mut last) = (ranges.first(), ranges.last());
    if o.diff_only {
        if diff.list.is_empty() {
            return Ok(false);
        }
        first = first.max(diff.first());
        last = last.min(diff.last());
        if first > last {
            return Ok(false);
        }
    }
    let geom = panel_geom(o, sel.changes, data, last);
    let mut painter = Painter::new(o, geom, sel.changes);
    if !o.diff_only && painter.head(out, data, name) {
        let wrote = out.len() > 0;
        flush(sink, out)?;
        return Ok(wrote);
    }
    let strip_on = strip_on(o);
    let all_shown = sel.ranges.is_empty() && !o.diff_only && !o.squeeze_blank;
    let untouched = !o.deco_enabled
        && !o.show_all
        && o.tabs == 0
        && sel.highlight.is_empty()
        && !wrap_enabled(o);
    if untouched && o.lang == Lang::Plaintext && all_shown && !strip_on {
        flush(sink, out)?;
        sink.write(data)?;
        return Ok(true);
    }
    // A short selection must not read the rest of a large file.
    let reach = if last <= 512 {
        memchr::memchr_iter(b'\n', data)
            .nth(last - 1)
            .map_or(data.len(), |i| i + 1)
    } else {
        data.len()
    };
    let has_escapes = (o.color_enabled || strip_on) && ansi::find_control(data, 0, reach) < reach;
    let strip = strip_on && has_escapes;
    painter.keeps_escapes = has_escapes && !strip;
    let trim_cr = o.deco_enabled && !o.show_all && o.style.decorates();
    let skippable = !all_shown && !strip && (!o.color_enabled || stateless(o.lang));
    let skippable_blood = !all_shown && !strip && o.lang == Lang::Blood && !skippable;

    if all_shown && !strip && o.color_enabled && parallel::pays_off(o.lang, data) {
        flush(sink, out)?;
        parallel::render(&painter, data, sel.highlight, trim_cr, sink)?;
        painter.footer(out);
        flush(sink, out)?;
        return Ok(true);
    }

    let mut clean = Vec::new();
    let mut pending = Pending::None;
    let mut lex = lex_state_normal();
    let (mut pos, mut line_no) = (0, 1);
    let (mut printed, mut skipped, mut blank_run) = (false, false, 0);
    let mut wrote = out.len() > 0;
    while pos < data.len() && line_no <= last {
        if (skippable || skippable_blood && lex.mode == LexMode::Normal) && line_no < first {
            let next = skip_lines(data, pos, &mut line_no, first, skippable_blood);
            if next > pos {
                skipped = true;
                pos = next;
                continue;
            }
        }
        let nl = find_byte(data, pos, data.len(), b'\n');
        let had_nl = nl < data.len();
        let (row_start, row_end) = (pos, nl);
        pos = nl + usize::from(had_nl);
        let line = &data[row_start..row_end];
        let mut shown = all_shown
            || line_no >= first
                && (sel.ranges.is_empty() || ranges.hit(line_no))
                && (!o.diff_only || diff.hit(line_no));
        if !shown {
            skipped = true;
        } else if o.squeeze_blank {
            if matches!(line, b"" | b"\r") {
                blank_run += 1;
                shown = blank_run <= o.squeeze_limit;
            } else {
                blank_run = 0;
            }
        }
        let mut src = line;
        if strip {
            clean.clear();
            ansi::strip_into(line, &mut pending, &mut clean);
            src = &clean;
        }
        line_no += 1;
        if !shown && !o.color_enabled {
            continue;
        }
        // CRLF is one line ending, so the lexer never sees the `\r`. The row still prints it
        // unless a decorated style owns its line endings.
        let lex_src = src.strip_suffix(b"\r").unwrap_or(src);
        if trim_cr {
            src = lex_src;
        }
        if !shown {
            scan_state_only(o.lang, lex_src, &mut lex);
            continue;
        }
        // A diff may select no physical rows, even with a nonempty change table.
        if o.diff_only && !printed && painter.head(out, data, name) {
            wrote |= out.len() > 0;
            flush(sink, out)?;
            return Ok(wrote);
        }
        if skipped && printed && o.deco_enabled && o.style.snip {
            painter.snip(out);
        }
        skipped = false;
        let hl = !sel.highlight.is_empty() && highlight.hit(line_no - 1);
        // Hand over the bytes past the row, so short tokens at its end copy fast too.
        let before = out.len();
        let window = if strip { &clean } else { &data[row_start..] };
        let row = (window, src.len());
        painter.lex_row(
            out,
            row,
            lex_src,
            (&mut lex, spans),
            line_no - 1,
            had_nl,
            hl,
        );
        printed |= out.len() > before;
        if out.len() >= FLUSH {
            wrote = true;
            flush(sink, out)?;
        }
    }
    if !o.diff_only || printed {
        painter.footer(out);
    }
    wrote |= out.len() > 0;
    flush(sink, out)?;
    Ok(wrote)
}
