//! `apps/bgrep/output/context.blood`.
use crate::*;

/// The renderer's fixed settings for one file.
#[derive(Debug)]
pub struct Paint {
/// The display path (raw OS bytes, `--path-separator` already applied).
pub path: Bytes,
/// The file's real path bytes: `--json` records name it, never `path` after `--path-separator`.
pub raw_path: Bytes,
pub field_sep: FieldSep,
pub ctx_field_sep: FieldSep,
pub fmt: Format,
pub json: bool,
pub only_matching: bool,
pub vimgrep: bool,
pub heading: bool,
pub ctx_sep_on: bool,
pub ctx_sep: Str,
pub with_filename: bool,
pub invert: bool,
pub word: bool,
pub ignore_case: bool,
pub fixed: bool,
pub no_unicode: bool,
pub query: Str,
pub patterns: Vec<Str>,
pub replace: Option<Str>,
}

/// Builds a [[Paint]] for `path` with one shared base literal; `path`, `field_sep`, the context
/// separator and the invert query/patterns are only copied when context rendering needs them.
#[inline]
pub fn make_paint(path: &[u8], opts: &Options, color: bool, shape: Shape) -> Paint {
let fmt: Format = fmt_for(opts, color);
let heading: bool = use_heading(opts);
let (ctx_sep_on, ctx_sep) = match &opts.context_separator {
Some(s) => (true, rt::owned(&s)),
None => (false, Str::new()),
};
let mut paint: Paint = Paint { path: Bytes::new(), raw_path: if opts.json {
path_bytes(path)
} else {
Bytes::new()
}, field_sep: FieldSep { custom: false, bytes: Bytes::new() }, ctx_field_sep: FieldSep { custom: false, bytes: Bytes::new() }, fmt, json: opts.json, only_matching: opts.only_matching, vimgrep: opts.vimgrep, heading, ctx_sep_on, ctx_sep, with_filename: opts.with_filename, invert: opts.invert, word: opts.word && !query_no_unicode(opts), ignore_case: opts.ignore_case, fixed: opts.fixed, no_unicode: opts.no_unicode, replace: None, query: Str::new(), patterns: Vec::new() };
if matches!(shape, Shape::Context) {
paint.path = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
paint.field_sep = clone_field_sep(&opts.field_sep);
paint.ctx_field_sep = clone_field_sep(&opts.field_context_sep);
paint.replace = match &opts.replace {
Some(t) => Some(rt::owned(&t)),
None => None,
};
if opts.invert {
paint.patterns = Vec::with_capacity(opts.patterns.len());
for i in 0..opts.patterns.len() as u64 {
paint.patterns.push(opts.patterns[i as usize].clone());
}
paint.query = opts.query.clone();
}
}
paint
}

/// One reusable ring slot holding a line waiting for its lookahead neighbours (`-B N`).
#[derive(Debug)]
pub struct WindowLine {
pub number: u64,
pub offset: u64,
pub text: Bytes,
pub matched: bool,
pub subs: Vec<Submatch>,
}

/// Per-file fixed-ring context window (`<= before + 1` reused buffers, zero per-line allocation
/// in steady state, O(1) `before` lookahead) plus `printed_any` for `--` / heading blank lines
/// across files.
#[derive(Debug)]
pub struct Ctx {
pub before: u64,
pub after: u64,
pub ring: Vec<WindowLine>,
pub head: u64,
pub count: u64,
pub match_in_ring: u64,
pub last_printed: u64,
pub last_match: u64,
pub printed_any: bool,
pub started: bool,
pub matched_lines: u64,
pub matches: u64,
pub last_end: u64,
pub last_printed_end: u64,
}

impl Ctx {
pub fn new(before: u64, after: u64) -> Ctx {
let ring: Vec<WindowLine> = if before > 0 {
Vec::with_capacity((if before <= 64 {
before + 2
} else {
66
}) as usize)
} else {
Vec::new()
};
Ctx { before, after, ring, head: 0, count: 0, match_in_ring: 0, last_printed: 0, last_match: 0, printed_any: false, started: false, matched_lines: 0, matches: 0, last_end: 0, last_printed_end: 0 }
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

pub(crate) fn make_inv_probe_opts(paint: &Paint) -> Options {
let mut probe_opts: Options = Options::new();
probe_opts.ignore_case = paint.ignore_case;
probe_opts.word = paint.word;
probe_opts.crlf = paint.fmt.crlf;
probe_opts.null_data = paint.fmt.term == 0;
probe_opts.fixed = paint.fixed;
probe_opts.no_unicode = paint.no_unicode;
probe_opts.query = paint.query.clone();
let mut pats: Vec<Str> = Vec::with_capacity(paint.patterns.len());
for i in 0..paint.patterns.len() as u64 {
pats.push(paint.patterns[i as usize].clone());
}
probe_opts.patterns = pats;
probe_opts.replace = match &paint.replace {
Some(t) => Some(rt::owned(&t)),
None => None,
};
probe_opts
}

pub(crate) fn emit_window_line(out: &mut Bytes, paint: &Paint, e: &Engine, number: u64, offset: u64, text: &[u8], matched: bool, subs: &[Submatch], printed_any: bool, last_printed: u64, last_printed_end: u64, started: bool) {
let kind: LineKind = if matched {
LineKind::Match
} else {
LineKind::Context
};
let need_inv_ctx_subs: bool = paint.invert && !matched && (paint.json || paint.only_matching || paint.vimgrep || matches!(paint.replace, Some(_)) || paint.fmt.color || paint.fmt.show_col);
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
let sc: Scan = match scan_part(text, &make_inv_probe_opts(paint), e, Some(1), true) { Ok(v) => v, Err(Errno { .. }) => Scan { lines: Vec::new(), binary: false }, };
let csubs = if !sc.lines.is_empty() {
&sc.lines[0].matches
} else {
subs
};
json_line_record(out, jpath, paint.fmt.show_line, number, offset, text, csubs, kind, &paint.replace, e);
} else {
json_line_record(out, jpath, paint.fmt.show_line, number, offset, text, subs, kind, &paint.replace, e);
}
} else {
if paint.heading && !started {
push_heading(out, &paint.path, paint.fmt, paint.with_filename, heading_gap(printed_any));
} else if printed_any && ((last_printed == 0 && !paint.heading) || (last_printed > 0 && offset > last_printed_end)) {
let sep: Option<Str> = if paint.ctx_sep_on {
Some(paint.ctx_sep.clone())
} else {
None
};
push_context_sep(out, &sep, paint.fmt);
}
let msep = paint.field_sep.or_default(b":");
let csep = paint.ctx_field_sep.or_default(b"-");
if need_inv_ctx_subs {
let sc: Scan = match scan_part(text, &make_inv_probe_opts(paint), e, Some(1), true) { Ok(v) => v, Err(Errno { .. }) => Scan { lines: Vec::new(), binary: false }, };
let csubs = if !sc.lines.is_empty() {
&sc.lines[0].matches
} else {
subs
};
if paint.only_matching && !csubs.is_empty() {
push_only_matching(out, &paint.path, number, offset, text, csubs, kind, csep, paint.fmt, &paint.replace, e);
} else if paint.vimgrep && !csubs.is_empty() {
push_vimgrep_line(out, &paint.path, number, offset, text, csubs, kind, csep, paint.fmt, &paint.replace, e);
} else {
push_prefix_at(out, &paint.path, number, first_col(csubs), offset, kind, msep, csep, paint.fmt);
push_line_body(out, text, csubs, kind, paint.fmt, &paint.replace, e);
}
} else if paint.only_matching && matched {
push_only_matching(out, &paint.path, number, offset, text, subs, kind, msep, paint.fmt, &paint.replace, e);
} else if paint.vimgrep && matched {
push_vimgrep_line(out, &paint.path, number, offset, text, subs, kind, msep, paint.fmt, &paint.replace, e);
} else {
let col: Option<u64> = if matched {
first_col(subs)
} else {
None
};
push_prefix_at(out, &paint.path, number, col, offset, kind, msep, csep, paint.fmt);
push_line_body(out, text, subs, kind, paint.fmt, &(if matched {
paint.replace.clone()
} else {
None
}), e);
}
}
}

impl Ctx {
/// Decides and pops the oldest ring slot once its lookahead neighbours are known.
pub fn decide_with(&mut self, out: &mut Bytes, paint: &Paint, e: &Engine) -> Result<(), NotFound> {
if self.count == 0 {
return Err(NotFound {  });
}
let idx: u64 = self.head;
let cap: u64 = self.ring.len() as u64;
let number: u64 = self.ring[idx as usize].number;
let offset: u64 = self.ring[idx as usize].offset;
let matched: bool = self.ring[idx as usize].matched;
if matched && self.match_in_ring > 0 {
self.match_in_ring = self.match_in_ring - 1;
}
let before_hit: bool = self.match_in_ring > 0;
self.count = self.count - 1;
self.head = if self.count == 0 {
0
} else if idx + 1 == cap {
0
} else {
idx + 1
};
let after_hit: bool = self.last_match > 0 && number > self.last_match && number - self.last_match <= self.after;
if matched || after_hit || before_hit {
let text = std::mem::take(&mut self.ring[idx as usize].text);
let subs = std::mem::take(&mut self.ring[idx as usize].subs);
let shown = self.emit_and_record(out, paint, e, number, offset, &text, matched, &subs);
self.ring[idx as usize].text = text;
self.ring[idx as usize].subs = subs;
shown?;
};
Ok(())
}
}

impl Ctx {
pub(crate) fn emit_and_record(&mut self, out: &mut Bytes, paint: &Paint, e: &Engine, number: u64, offset: u64, text: &[u8], matched: bool, subs: &[Submatch]) -> Result<(), NotFound> {
emit_window_line(out, paint, e, number, offset, text, matched, subs, self.printed_any, self.last_printed, self.last_printed_end, self.started);
self.started = true;
if !paint.json {
self.printed_any = true;
}
self.last_printed = number;
self.last_printed_end = offset + text.len() as u64;
if matched {
self.last_match = number;
self.matched_lines = self.matched_lines + 1;
self.matches = self.matches + subs.len() as u64;
self.last_end = offset + text.len() as u64;
};
Ok(())
}
}

impl Ctx {
/// Feeds one line into the fixed ring buffer (reusing slot storage once warmed up) and
/// decides every line whose lookahead neighbours are already known.
pub fn push_with(&mut self, out: &mut Bytes, paint: &Paint, e: &Engine, number: u64, offset: u64, text: &[u8], matched: bool, subs: &Vec<Submatch>) -> Result<(), NotFound> {
if self.before == 0 {
let after_hit: bool = self.last_match > 0 && number > self.last_match && number - self.last_match <= self.after;
if matched || after_hit {
self.emit_and_record(out, paint, e, number, offset, text, matched, subs)?;
}
return Ok(());
}
if self.count == self.ring.len() as u64 {
let mut owned: Bytes = Bytes::with_capacity(text.len());
rt::push_bytes(&mut owned, text);
let mut svec: Vec<Submatch> = Vec::with_capacity(subs.len());
for k in 0..subs.len() as u64 {
svec.push(Submatch { start: subs[k as usize].start, end: subs[k as usize].end });
}
self.ring.push(WindowLine { number, offset, text: owned, matched, subs: svec });
} else {
let cap: u64 = self.ring.len() as u64;
let raw_slot: u64 = self.head + self.count;
let slot: u64 = if raw_slot >= cap {
raw_slot - cap
} else {
raw_slot
};
self.ring[slot as usize].number = number;
self.ring[slot as usize].offset = offset;
self.ring[slot as usize].text.clear();
rt::push_bytes(&mut self.ring[slot as usize].text, text);
self.ring[slot as usize].matched = matched;
self.ring[slot as usize].subs.clear();
for k in 0..subs.len() as u64 {
self.ring[slot as usize].subs.push(Submatch { start: subs[k as usize].start, end: subs[k as usize].end });
}
}
self.count = self.count + 1;
if matched {
self.match_in_ring = self.match_in_ring + 1;
}
while self.count > self.before {
Ctx::decide_with(self, out, paint, e)?;
}
Ok(())
}
}

impl Ctx {
/// Prints what the window still owes when output stops at a line it never prints (ripgrep ending a
/// mapped file at a printed NUL line): pending lines from byte `owed` on are `-B` lines of the
/// match that stopped it, and earlier ones print only as `-A` lines. Leaves the window empty.
pub fn stop_at(&mut self, out: &mut Bytes, paint: &Paint, e: &Engine, owed: u64) -> Result<(), NotFound> {
while self.count > 0 {
if self.match_in_ring == 0 && self.ring[self.head as usize].offset >= owed {
self.match_in_ring = 1;
}
Ctx::decide_with(self, out, paint, e)?;
}
self.match_in_ring = 0;
Ok(())
}
}

impl Ctx {
/// Prints every line still in the window, after the last line of the file.
pub fn finish_with(&mut self, out: &mut Bytes, paint: &Paint, e: &Engine) -> Result<(), NotFound> {
while self.count > 0 {
Ctx::decide_with(self, out, paint, e)?;
}
Ok(())
}
}

/// Whether `c` has zero matches inside `c.ring` and every buffered line is already strictly past
/// `c.last_match + c.after`, so a subsequent zero-hit chunk cannot emit any prior ring entry.
#[inline]
pub fn ctx_is_idle(c: &Ctx, first_line: u64) -> bool {
if c.match_in_ring > 0 {
return false;
}
if c.last_match > 0 {
if first_line <= c.count {
return false;
}
let oldest: u64 = first_line - c.count;
if oldest <= sat_add(c.last_match, c.after) {
return false;
}
}
true
}

/// Replaces `c.ring` (caller verified [[ctx_is_idle]]) with the `c.before` lines stored in `tail`,
/// starting at 1-based line `tail_first_line` and byte offset `tail_base`.
pub fn replace_context_tail(c: &mut Ctx, tail: &[u8], tail_first_line: u64, tail_base: u64) {
c.head = 0;
c.count = 0;
c.match_in_ring = 0;
let mut at: u64 = 0;
let mut num: u64 = tail_first_line;
let mut slot: u64 = 0;
while at < tail.len() as u64 && slot < c.before {
let end: u64 = rt::bytes::find_byte(tail, at, tail.len() as u64, NL);
let full_end: u64 = if end < tail.len() as u64 {
end + 1
} else {
end
};
let txt = &tail[at as usize..full_end as usize];
if slot == c.ring.len() as u64 {
let mut owned: Bytes = Bytes::with_capacity(txt.len());
rt::push_bytes(&mut owned, txt);
c.ring.push(WindowLine { number: num, offset: tail_base + at, text: owned, matched: false, subs: Vec::new() });
} else {
c.ring[slot as usize].number = num;
c.ring[slot as usize].offset = tail_base + at;
c.ring[slot as usize].text.clear();
rt::push_bytes(&mut c.ring[slot as usize].text, txt);
c.ring[slot as usize].matched = false;
c.ring[slot as usize].subs.clear();
}
c.count += 1;
slot += 1;
at = full_end;
num += 1;
}
}

/// Finds the byte offset of the last `want` lines in `data`, returning `(found_lines, start_off)`.
pub fn tail_lines_start(data: &[u8], want: u64) -> (u64, u64) {
let mut pos: u64 = data.len() as u64;
let mut found: u64 = 0;
while found < want && pos > 0 {
let probe: u64 = if data[(pos - 1) as usize] == NL {
pos - 1
} else {
pos
};
pos = line_begin(data, probe);
found += 1;
}
(found, pos)
}

/// Fast-skips a zero-match streaming chunk in `Shape.Context` when no match sits in `c.ring` and
/// every buffered line is already past `c.last_match + c.after`. Retains only the last `c.before`
/// lines via backward AVX2 `line_begin`, updating `line_no` (and skipping `count_byte(NL)` when
/// `!exact_line_no` and at least one unprinted line was skipped). Returns `true` if skipped.
pub fn skip_zero_hit_context(c: &mut Ctx, part: &[u8], line_no: &mut u64, base: u64, exact_line_no: bool) -> bool {
let first_line: u64 = *line_no;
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
let mut pos: u64 = part.len() as u64;
let mut found_lines: u64 = 0;
while found_lines < c.before && pos > 0 {
let probe: u64 = if part[(pos - 1) as usize] == NL {
pos - 1
} else {
pos
};
pos = line_begin(part, probe);
found_lines += 1;
}
if found_lines < c.before {
return false;
}
if !exact_line_no && pos == 0 {
return false;
}
let tail_first_line: u64 = if exact_line_no {
let nl_total: u64 = count_byte_avx2(part, NL);
let total_lines: u64 = if part[part.len() - 1] == NL {
nl_total
} else {
nl_total + 1
};
*line_no = first_line + nl_total;
first_line + (total_lines - c.before)
} else {
// `pos > 0` guarantees at least one unprinted line precedes `part[pos..]`.
let tf: u64 = sat_add(first_line, 1);
*line_no = sat_add(tf, c.before);
tf
};
replace_context_tail(c, &part[pos as usize..part.len()], tail_first_line, base + pos);
true
}

/// Feeds one block's lines through the context window: `first_line` is the block's first line
/// number and `base` its first byte, so the window sees file-wide numbers and offsets.
/// `last_line` (when not 0) stops after the last line a `-m` budget still needs.
/// Jumps directly across wide non-context gaps between matches (or past the final match) using
/// backward AVX2 `tail_lines_start`, making rare context searches O(matches * (before + after)).
pub fn feed_lines(c: &mut Ctx, out: &mut Bytes, paint: &Paint, e: &Engine, data: &[u8], scan: &Scan, first_line: u64, base: u64, last_line: u64) -> Result<(), NotFound> {
let mut k: u64 = 0;
let mut at: u64 = 0;
let mut number: u64 = first_line;
while at < data.len() as u64 {
if last_line > 0 && number > last_line {
break;
}
// Once the ring holds no pending match and we are strictly past the trailing `-A` window,
// skip straight to the `before` lines preceding the next match (or the block tail).
if ctx_is_idle(c, number) {
if k < scan.lines.len() as u64 {
let lm_start: u64 = scan.lines[k as usize].start;
let next_num: u64 = first_line - 1 + scan.lines[k as usize].number;
if lm_start > at {
if c.before == 0 {
c.head = 0;
c.count = 0;
at = lm_start;
number = next_num;
continue;
}
let (found_b, rel_off) = tail_lines_start(&data[at as usize..lm_start as usize], c.before);
if rel_off > 0 {
c.head = 0;
c.count = 0;
at = at + rel_off;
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
let (found_b, rel_off) = tail_lines_start(&data[at as usize..data.len()], c.before);
if rel_off > 0 {
// Drain any oldest lines in ring that will not be needed (already past after-window & match_in_ring==0).
let skipped_nl: u64 = if paint.fmt.show_line || paint.json {
count_byte_avx2(&data[at as usize..(at + rel_off) as usize], NL)
} else {
sat_add(found_b, 2)
};
c.head = 0;
c.count = 0;
at = at + rel_off;
number = sat_add(number, skipped_nl);
continue;
}
}
}
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, NL);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
let local: u64 = number - first_line + 1;
let text = &data[at as usize..full_end as usize];
if k < scan.lines.len() as u64 && scan.lines[k as usize].number == local {
Ctx::push_with(c, out, paint, e, number, base + at, text, true, &scan.lines[k as usize].matches)?;
k = k + 1;
} else {
let none: Vec<Submatch> = Vec::new();
Ctx::push_with(c, out, paint, e, number, base + at, text, false, &none)?;
}
if full_end == end && end == data.len() as u64 {
break;
}
at = full_end;
number = number + 1;
}
Ok(())
}

/// Feeds one `--null-data` block's records through the context window: records are split on
/// `paint.fmt.term` (NUL), so a record's own newlines stay inside one printed unit.
pub fn feed_records(c: &mut Ctx, out: &mut Bytes, paint: &Paint, e: &Engine, data: &[u8], scan: &Scan, first_line: u64, base: u64, last_line: u64) -> Result<(), NotFound> {
let term: u8 = paint.fmt.term;
let mut k: u64 = 0;
let mut at: u64 = 0;
let mut number: u64 = first_line;
while at < data.len() as u64 {
if last_line > 0 && number > last_line {
break;
}
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, term);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
let local: u64 = number - first_line + 1;
let text = &data[at as usize..full_end as usize];
if k < scan.lines.len() as u64 && scan.lines[k as usize].number == local {
Ctx::push_with(c, out, paint, e, number, base + at, text, true, &scan.lines[k as usize].matches)?;
k = k + 1;
} else {
let none: Vec<Submatch> = Vec::new();
Ctx::push_with(c, out, paint, e, number, base + at, text, false, &none)?;
}
if full_end == end && end == data.len() as u64 {
break;
}
at = full_end;
number = number + 1;
}
Ok(())
}
