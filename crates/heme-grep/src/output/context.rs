//! Bounded-ring context window (`Paint`, `WindowLine`, `Ctx`), zero-hit skipping, and block feeding.
use crate::*;

/// The renderer's fixed settings for one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paint {
    /// The display path (raw OS bytes, `--path-separator` already applied).
    pub path: Vec<u8>,
    /// The file's real path bytes: `--json` records name it, never `path` after `--path-separator`.
    pub raw_path: Vec<u8>,
    pub field_sep: FieldSep,
    pub ctx_field_sep: FieldSep,
    pub fmt: Format,
    pub json: bool,
    pub only_matching: bool,
    pub vimgrep: bool,
    pub heading: bool,
    pub ctx_sep_on: bool,
    pub ctx_sep: String,
    pub with_filename: bool,
    pub invert: bool,
    pub word: bool,
    pub ignore_case: bool,
    pub fixed: bool,
    pub no_unicode: bool,
    pub query: String,
    pub patterns: Vec<String>,
    pub replace: Option<String>,
}

/// Builds a `Paint` for `path` with one shared base literal; `path`, `field_sep`, the context
/// separator and the invert query/patterns are only copied when context rendering needs them.
#[inline]
pub fn make_paint(path: &[u8], opts: &Options, color: bool, shape: Shape) -> Paint {
    let fmt = fmt_for(opts, color);
    let heading = use_heading(opts);
    let (ctx_sep_on, ctx_sep) = match &opts.context_separator {
        Some(s) => (true, s.to_string()),
        None => (false, String::new()),
    };
    let mut paint = Paint {
        path: Vec::new(),
        raw_path: if opts.json {
            path_bytes(path)
        } else {
            Vec::new()
        },
        field_sep: FieldSep::default(),
        ctx_field_sep: FieldSep::default(),
        fmt,
        json: opts.json,
        only_matching: opts.only_matching,
        vimgrep: opts.vimgrep,
        heading,
        ctx_sep_on,
        ctx_sep,
        with_filename: opts.with_filename,
        invert: opts.invert,
        word: opts.word && !query_no_unicode(opts),
        ignore_case: opts.ignore_case,
        fixed: opts.fixed,
        no_unicode: opts.no_unicode,
        replace: None,
        query: String::new(),
        patterns: Vec::new(),
    };
    if matches!(shape, Shape::Context) {
        paint.path = shown_path_bytes(path, opts.path_separator);
        paint.field_sep = clone_field_sep(&opts.field_sep);
        paint.ctx_field_sep = clone_field_sep(&opts.field_context_sep);
        paint.replace = opts.replace.as_ref().map(|t| t.to_string());
        if opts.invert {
            paint.patterns = Vec::with_capacity(opts.patterns.len());
            for i in 0..opts.patterns.len() {
                paint.patterns.push(opts.patterns[i].clone());
            }
            paint.query = opts.query.clone();
        }
    }
    paint
}

/// One reusable ring slot holding a line waiting for its lookahead neighbours (`-B N`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowLine {
    pub number: usize,
    pub offset: usize,
    pub text: Vec<u8>,
    pub matched: bool,
    pub subs: Vec<Submatch>,
}

/// Per-file fixed-ring context window (`<= before + 1` reused buffers, zero per-line allocation
/// in steady state, O(1) `before` lookahead) plus `printed_any` for `--` / heading blank lines
/// across files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ctx {
    pub before: usize,
    pub after: usize,
    pub ring: Vec<WindowLine>,
    pub head: usize,
    pub count: usize,
    pub match_in_ring: usize,
    pub last_printed: usize,
    pub last_match: usize,
    pub printed_any: bool,
    pub started: bool,
    pub matched_lines: usize,
    pub matches: usize,
    pub last_end: usize,
    pub last_printed_end: usize,
}

impl Ctx {
    pub fn new(before: usize, after: usize) -> Ctx {
        let ring = if before > 0 {
            Vec::with_capacity(if before <= 64 { before + 2 } else { 66 })
        } else {
            Vec::new()
        };
        Ctx {
            before,
            after,
            ring,
            head: 0,
            count: 0,
            match_in_ring: 0,
            last_printed: 0,
            last_match: 0,
            printed_any: false,
            started: false,
            matched_lines: 0,
            matches: 0,
            last_end: 0,
            last_printed_end: 0,
        }
    }
}

impl Ctx {
    /// Starts a file: keeps the allocated ring slots for reuse, clears indices/counters; `printed_any` survives.
    pub fn begin_file(&mut self) {
        self.head = 0;
        self.count = 0;
        self.match_in_ring = 0;
        self.last_printed = 0;
        self.last_match = 0;
        self.started = false;
        self.matched_lines = 0;
        self.matches = 0;
        self.last_end = 0;
        self.last_printed_end = 0;
    }
}

pub fn make_inv_probe_opts(paint: &Paint) -> Options {
    let mut probe_opts = Options::new();
    probe_opts.ignore_case = paint.ignore_case;
    probe_opts.word = paint.word;
    probe_opts.crlf = paint.fmt.crlf;
    probe_opts.fixed = paint.fixed;
    probe_opts.no_unicode = paint.no_unicode;
    probe_opts.query = paint.query.clone();
    let mut pats = Vec::with_capacity(paint.patterns.len());
    for i in 0..paint.patterns.len() {
        pats.push(paint.patterns[i].clone());
    }
    probe_opts.patterns = pats;
    probe_opts.replace = paint.replace.as_ref().map(|t| t.to_string());
    probe_opts
}

pub fn emit_window_line(
    out: &mut Vec<u8>,
    paint: &Paint,
    e: &Engine,
    number: usize,
    offset: usize,
    text: &[u8],
    matched: bool,
    subs: &[Submatch],
    printed_any: bool,
    last_printed: usize,
    last_printed_end: usize,
    started: bool,
) {
    let kind = if matched {
        LineKind::Match
    } else {
        LineKind::Context
    };
    let need_inv_ctx_subs = paint.invert
        && !matched
        && (paint.json
            || paint.only_matching
            || paint.replace.is_some()
            || paint.fmt.color
            || paint.fmt.show_col);
    if paint.json {
        // `--json` names the real path; `--path-separator` rewrites displayed paths only.
        let jpath = if !paint.raw_path.is_empty() {
            &paint.raw_path[..]
        } else {
            &paint.path[..]
        };
        if !started {
            json_begin(out, jpath);
        }
        if need_inv_ctx_subs {
            let sc = match scan_block(text, &make_inv_probe_opts(paint), e, Some(1), true) {
                Ok(v) => v,
                Err(os::Errno { .. }) => Scan {
                    lines: Vec::new(),
                    binary: false,
                },
            };
            let csubs = if !sc.lines.is_empty() {
                &sc.lines[0].matches[..]
            } else {
                subs
            };
            json_line_record(
                out,
                jpath,
                paint.fmt.show_line,
                number,
                offset,
                text,
                csubs,
                kind,
                paint.replace.as_deref(),
                e,
            );
        } else {
            json_line_record(
                out,
                jpath,
                paint.fmt.show_line,
                number,
                offset,
                text,
                subs,
                kind,
                paint.replace.as_deref(),
                e,
            );
        }
    } else {
        if paint.heading && !started {
            push_heading(
                out,
                &paint.path[..],
                paint.fmt,
                paint.with_filename,
                heading_gap(printed_any),
            );
        } else if printed_any
            && ((last_printed == 0 && !paint.heading)
                || (last_printed > 0 && offset > last_printed_end))
        {
            let sep: Option<String> = if paint.ctx_sep_on {
                Some(paint.ctx_sep.clone())
            } else {
                None
            };
            push_context_sep(out, sep.as_deref(), paint.fmt);
        }
        let msep = paint.field_sep.or_default(b":");
        let csep = paint.ctx_field_sep.or_default(b"-");
        if need_inv_ctx_subs {
            let sc = match scan_block(text, &make_inv_probe_opts(paint), e, Some(1), true) {
                Ok(v) => v,
                Err(os::Errno { .. }) => Scan {
                    lines: Vec::new(),
                    binary: false,
                },
            };
            let csubs = if !sc.lines.is_empty() {
                &sc.lines[0].matches[..]
            } else {
                subs
            };
            if paint.only_matching && !csubs.is_empty() {
                push_only_matching(
                    out,
                    &paint.path[..],
                    number,
                    offset,
                    text,
                    csubs,
                    kind,
                    csep,
                    paint.fmt,
                    paint.replace.as_deref(),
                    e,
                );
            } else {
                push_prefix_at(
                    out,
                    &paint.path[..],
                    number,
                    first_col(csubs),
                    offset,
                    kind,
                    msep,
                    csep,
                    paint.fmt,
                );
                push_line_body(
                    out,
                    text,
                    csubs,
                    kind,
                    paint.fmt,
                    paint.replace.as_deref(),
                    e,
                );
            }
        } else if paint.only_matching && matched {
            push_only_matching(
                out,
                &paint.path[..],
                number,
                offset,
                text,
                subs,
                kind,
                msep,
                paint.fmt,
                paint.replace.as_deref(),
                e,
            );
        } else if paint.vimgrep && matched {
            push_vimgrep_line(
                out,
                &paint.path[..],
                number,
                offset,
                text,
                subs,
                kind,
                msep,
                paint.fmt,
                paint.replace.as_deref(),
                e,
            );
        } else {
            let col: Option<usize> = if matched { first_col(subs) } else { None };
            push_prefix_at(
                out,
                &paint.path[..],
                number,
                col,
                offset,
                kind,
                msep,
                csep,
                paint.fmt,
            );
            push_line_body(
                out,
                text,
                subs,
                kind,
                paint.fmt,
                if matched {
                    paint.replace.as_deref()
                } else {
                    None
                },
                e,
            );
        }
    }
}

impl Ctx {
    /// Decides and pops the oldest ring slot once its lookahead neighbours are known.
    pub fn decide_with(
        &mut self,
        out: &mut Vec<u8>,
        paint: &Paint,
        e: &Engine,
    ) -> Result<(), NotFound> {
        if self.count == 0 {
            return Err(NotFound {});
        }
        let idx = self.head;
        let cap = self.ring.len();
        let number = self.ring[idx].number;
        let offset = self.ring[idx].offset;
        let matched = self.ring[idx].matched;
        if matched && self.match_in_ring > 0 {
            self.match_in_ring -= 1;
        }
        let before_hit = self.match_in_ring > 0;
        self.count -= 1;
        self.head = if self.count == 0 {
            0
        } else if idx + 1 == cap {
            0
        } else {
            idx + 1
        };
        let after_hit = self.last_match > 0
            && number > self.last_match
            && number - self.last_match <= self.after;
        if matched || after_hit || before_hit {
            let slot = std::mem::take(&mut self.ring[idx]);
            self.emit_and_record(
                out,
                paint,
                e,
                number,
                offset,
                &slot.text[..],
                matched,
                &slot.subs[..],
            )?;
            self.ring[idx] = slot;
        }
        Ok(())
    }
}

impl Ctx {
    pub fn emit_and_record(
        &mut self,
        out: &mut Vec<u8>,
        paint: &Paint,
        e: &Engine,
        number: usize,
        offset: usize,
        text: &[u8],
        matched: bool,
        subs: &[Submatch],
    ) -> Result<(), NotFound> {
        emit_window_line(
            out,
            paint,
            e,
            number,
            offset,
            text,
            matched,
            subs,
            self.printed_any,
            self.last_printed,
            self.last_printed_end,
            self.started,
        );
        self.started = true;
        if !paint.json {
            self.printed_any = true;
        }
        self.last_printed = number;
        self.last_printed_end = offset + text.len();
        if matched {
            self.last_match = number;
            self.matched_lines += 1;
            self.matches += subs.len();
            self.last_end = offset + text.len();
        }
        Ok(())
    }
}

impl Ctx {
    /// Feeds one line into the fixed ring buffer (reusing slot storage once warmed up) and
    /// decides every line whose lookahead neighbours are already known.
    pub fn push_with(
        &mut self,
        out: &mut Vec<u8>,
        paint: &Paint,
        e: &Engine,
        number: usize,
        offset: usize,
        text: &[u8],
        matched: bool,
        subs: &[Submatch],
    ) -> Result<(), NotFound> {
        if self.before == 0 {
            let after_hit = self.last_match > 0
                && number > self.last_match
                && number - self.last_match <= self.after;
            if matched || after_hit {
                self.emit_and_record(out, paint, e, number, offset, text, matched, subs)?;
            }
            return Ok(());
        }
        if self.count == self.ring.len() {
            let mut owned = Vec::with_capacity(text.len());
            owned.extend_from_slice(text);
            let mut svec = Vec::with_capacity(subs.len());
            for k in 0..subs.len() {
                svec.push(Submatch {
                    start: subs[k].start,
                    end: subs[k].end,
                });
            }
            self.ring.push(WindowLine {
                number,
                offset,
                text: owned,
                matched,
                subs: svec,
            });
        } else {
            let cap = self.ring.len();
            let raw_slot = self.head + self.count;
            let slot: usize = if raw_slot >= cap {
                raw_slot - cap
            } else {
                raw_slot
            };
            self.ring[slot].number = number;
            self.ring[slot].offset = offset;
            self.ring[slot].text.clear();
            self.ring[slot].text.extend_from_slice(text);
            self.ring[slot].matched = matched;
            self.ring[slot].subs.clear();
            for k in 0..subs.len() {
                self.ring[slot].subs.push(Submatch {
                    start: subs[k].start,
                    end: subs[k].end,
                });
            }
        }
        self.count += 1;
        if matched {
            self.match_in_ring += 1;
        }
        while self.count > self.before {
            self.decide_with(out, paint, e)?;
        }
        Ok(())
    }
}

impl Ctx {
    /// Prints what the window still owes when output stops at a line it never prints (ripgrep ending a
    /// mapped file at a printed NUL line): pending lines from byte `owed` on are `-B` lines of the
    /// match that stopped it, and earlier ones print only as `-A` lines. Leaves the window empty.
    pub fn stop_at(
        &mut self,
        out: &mut Vec<u8>,
        paint: &Paint,
        e: &Engine,
        owed: usize,
    ) -> Result<(), NotFound> {
        while self.count > 0 {
            if self.match_in_ring == 0 && self.ring[self.head].offset >= owed {
                self.match_in_ring = 1;
            }
            self.decide_with(out, paint, e)?;
        }
        self.match_in_ring = 0;
        Ok(())
    }
}

impl Ctx {
    /// Prints every line still in the window, after the last line of the file.
    pub fn finish_with(
        &mut self,
        out: &mut Vec<u8>,
        paint: &Paint,
        e: &Engine,
    ) -> Result<(), NotFound> {
        while self.count > 0 {
            self.decide_with(out, paint, e)?;
        }
        Ok(())
    }
}

/// Whether `c` has zero matches inside `c.ring` and every buffered line is already strictly past
/// `c.last_match + c.after`, so a subsequent zero-hit chunk cannot emit any prior ring entry.
#[inline]
pub fn ctx_is_idle(c: &Ctx, first_line: usize) -> bool {
    if c.match_in_ring > 0 {
        return false;
    }
    if c.last_match > 0 {
        if first_line <= c.count {
            return false;
        }
        let oldest = first_line - c.count;
        if oldest <= sat_add(c.last_match, c.after) {
            return false;
        }
    }
    true
}

/// Replaces `c.ring` (caller verified `ctx_is_idle`) with the `c.before` lines stored in `tail`,
/// starting at 1-based line `tail_first_line` and byte offset `tail_base`.
pub fn replace_context_tail(c: &mut Ctx, tail: &[u8], tail_first_line: usize, tail_base: usize) {
    c.head = 0;
    c.count = 0;
    c.match_in_ring = 0;
    let mut at: usize = 0;
    let mut num = tail_first_line;
    let mut slot: usize = 0;
    while at < tail.len() && slot < c.before {
        let end = find_byte(tail, at, tail.len(), NL);
        let full_end: usize = if end < tail.len() { end + 1 } else { end };
        let txt = &tail[at..full_end];
        if slot == c.ring.len() {
            let mut owned = Vec::with_capacity(txt.len());
            owned.extend_from_slice(txt);
            c.ring.push(WindowLine {
                number: num,
                offset: tail_base + at,
                text: owned,
                matched: false,
                subs: Vec::new(),
            });
        } else {
            c.ring[slot].number = num;
            c.ring[slot].offset = tail_base + at;
            c.ring[slot].text.clear();
            c.ring[slot].text.extend_from_slice(txt);
            c.ring[slot].matched = false;
            c.ring[slot].subs.clear();
        }
        c.count += 1;
        slot += 1;
        at = full_end;
        num += 1;
    }
}

/// Finds the byte offset of the last `want` lines in `data`, returning `(found_lines, start_off)`.
pub fn tail_lines_start(data: &[u8], want: usize) -> (usize, usize) {
    let mut pos = data.len();
    let mut found: usize = 0;
    while found < want && pos > 0 {
        let probe: usize = if data[pos - 1] == NL { pos - 1 } else { pos };
        pos = line_begin(data, probe);
        found += 1;
    }
    (found, pos)
}

/// Fast-skips a zero-match streaming chunk in `Shape.Context` when no match sits in `c.ring` and
/// every buffered line is already past `c.last_match + c.after`. Retains only the last `c.before`
/// lines via backward AVX2 `line_begin`, updating `line_no` (and skipping `count_byte(NL)` when
/// `!exact_line_no` and at least one unprinted line was skipped). Returns `true` if skipped.
pub fn skip_zero_hit_context(
    c: &mut Ctx,
    part: &[u8],
    line_no: &mut usize,
    base: usize,
    exact_line_no: bool,
) -> bool {
    let first_line = *line_no;
    if part.is_empty() || !ctx_is_idle(c, first_line) {
        return false;
    }
    if c.before == 0 {
        if exact_line_no {
            *line_no = first_line + count_byte_avx2(part, NL);
        } else {
            // At least one line skipped; gap >= 2 preserves `--` separator detection.
            *line_no = sat_add(first_line, 2);
        }
        return true;
    }
    // Walk backwards across `c.before` complete lines from the end of `part`.
    let mut pos = part.len();
    let mut found_lines: usize = 0;
    while found_lines < c.before && pos > 0 {
        let probe: usize = if part[pos - 1] == NL { pos - 1 } else { pos };
        pos = line_begin(part, probe);
        found_lines += 1;
    }
    if found_lines < c.before {
        return false;
    }
    if !exact_line_no && pos == 0 {
        return false;
    }
    let tail_first_line: usize = if exact_line_no {
        let nl_total = count_byte_avx2(part, NL);
        let total_lines: usize = if part[part.len() - 1] == NL {
            nl_total
        } else {
            nl_total + 1
        };
        *line_no = first_line + nl_total;
        first_line + (total_lines - c.before)
    } else {
        // `pos > 0` guarantees at least one unprinted line precedes `part[pos..]`.
        let tf = sat_add(first_line, 1);
        *line_no = sat_add(tf, c.before);
        tf
    };
    replace_context_tail(c, &part[pos..], tail_first_line, base + pos);
    true
}

/// Feeds one block's lines through the context window: `first_line` is the block's first line
/// number and `base` its first byte, so the window sees file-wide numbers and offsets.
/// `last_line` (when not 0) stops after the last line a `-m` budget still needs.
/// Jumps directly across wide non-context gaps between matches (or past the final match) using
/// backward AVX2 `tail_lines_start`, making rare context searches O(matches * (before + after)).
pub fn feed_lines(
    c: &mut Ctx,
    out: &mut Vec<u8>,
    paint: &Paint,
    e: &Engine,
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    last_line: usize,
) -> Result<(), NotFound> {
    let mut k: usize = 0;
    let mut at: usize = 0;
    let mut number = first_line;
    while at < data.len() {
        if last_line > 0 && number > last_line {
            break;
        }
        // Once the ring holds no pending match and we are strictly past the trailing `-A` window,
        // skip straight to the `before` lines preceding the next match (or the block tail).
        if ctx_is_idle(c, number) {
            if k < scan.lines.len() {
                let lm_start = scan.lines[k].start;
                let next_num = first_line - 1 + scan.lines[k].number;
                if lm_start > at {
                    if c.before == 0 {
                        c.head = 0;
                        c.count = 0;
                        at = lm_start;
                        number = next_num;
                        continue;
                    }
                    let (found_b, rel_off) = tail_lines_start(&data[at..lm_start], c.before);
                    if rel_off > 0 {
                        c.head = 0;
                        c.count = 0;
                        at += rel_off;
                        number = next_num - found_b;
                        continue;
                    }
                }
            } else {
                // No more matches in `scan`: only retain up to `c.before` trailing lines for next block.
                if c.before == 0 {
                    break;
                }
                if last_line > 0 {
                    break;
                }
                let (found_b, rel_off) = tail_lines_start(&data[at..], c.before);
                if rel_off > 0 {
                    // Drain any oldest lines in ring that will not be needed (already past after-window & match_in_ring==0).
                    let skipped_nl: usize = if paint.fmt.show_line || paint.json {
                        count_byte_avx2(&data[at..at + rel_off], NL)
                    } else {
                        sat_add(found_b, 2)
                    };
                    c.head = 0;
                    c.count = 0;
                    at += rel_off;
                    number = sat_add(number, skipped_nl);
                    continue;
                }
            }
        }
        let end = find_byte(data, at, data.len(), NL);
        let full_end: usize = if end < data.len() { end + 1 } else { end };
        let local = number - first_line + 1;
        let text = &data[at..full_end];
        if k < scan.lines.len() && scan.lines[k].number == local {
            c.push_with(
                out,
                paint,
                e,
                number,
                base + at,
                text,
                true,
                &scan.lines[k].matches,
            )?;
            k += 1;
        } else {
            let none: Vec<Submatch> = Vec::new();
            c.push_with(out, paint, e, number, base + at, text, false, &none)?;
        }
        if full_end == end && end == data.len() {
            break;
        }
        at = full_end;
        number += 1;
    }
    Ok(())
}

/// Feeds one `--null-data` block's records through the context window: records are split on
/// `paint.fmt.term` (NUL), so a record's own newlines stay inside one printed unit.
pub fn feed_records(
    c: &mut Ctx,
    out: &mut Vec<u8>,
    paint: &Paint,
    e: &Engine,
    data: &[u8],
    scan: &Scan,
    first_line: usize,
    base: usize,
    last_line: usize,
) -> Result<(), NotFound> {
    let term = paint.fmt.term;
    let mut k: usize = 0;
    let mut at: usize = 0;
    let mut number = first_line;
    while at < data.len() {
        if last_line > 0 && number > last_line {
            break;
        }
        let end = find_byte(data, at, data.len(), term);
        let full_end: usize = if end < data.len() { end + 1 } else { end };
        let local = number - first_line + 1;
        let text = &data[at..full_end];
        if k < scan.lines.len() && scan.lines[k].number == local {
            c.push_with(
                out,
                paint,
                e,
                number,
                base + at,
                text,
                true,
                &scan.lines[k].matches,
            )?;
            k += 1;
        } else {
            let none: Vec<Submatch> = Vec::new();
            c.push_with(out, paint, e, number, base + at, text, false, &none)?;
        }
        if full_end == end && end == data.len() {
            break;
        }
        at = full_end;
        number += 1;
    }
    Ok(())
}
