//! `apps/bgrep/search/multiline.blood`.
use crate::*;

/// One raw multiline match span plus its enclosing line end (`block_end`) and whether an empty
/// match sits right after a `\n`-ending span (`opens_next`), so the next line stays matched when
/// the `-m` budget allows without counting a separate submatch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MSpan {
pub(crate) start: u64,
pub(crate) end: u64,
pub(crate) block_end: u64,
pub(crate) opens_next: bool,
}

/// One contiguous range of physical lines covered by one or more multiline matches.
#[derive(Debug)]
pub struct MultiBlock {
pub start: u64,
pub full_end: u64,
pub first_line: u64,
pub line_count: u64,
pub subs: Vec<Submatch>,
}

/// Raw multiline match collection over `data`, tracking coalesced blocks and `-c` step counts.
#[derive(Debug)]
pub struct MultiScan {
pub blocks: Vec<MultiBlock>,
pub c_steps: u64,
pub total_lines: u64,
pub total_matches: u64,
pub budget_hit: bool,
}

/// Zero-allocation summary state for `-U` count, list, files-without-match, and quiet modes.
#[derive(Clone, Copy, Debug)]
pub struct MultiSummary {
pub blocks: u64,
pub hits: u64,
pub total_lines: u64,
pub total_matches: u64,
pub last_full_end: u64,
pub budget_hit: bool,
}

#[inline]
pub(crate) fn multi_summary_push(sum: &mut MultiSummary, data: &[u8], sp_lo: u64, sp_hi: u64, le: u64, limit: Option<u64>, need_lines: bool) -> bool {
let eof_empty: bool = sp_lo == sp_hi && sp_lo == data.len() as u64;
// The last budgeted block still reports every span wholly inside its lines.
let extends: bool = sum.blocks > 0 && sp_lo < sum.last_full_end;
if reached_limit(sum.hits, limit) && !(extends && sp_hi <= sum.last_full_end) {
sum.budget_hit = true;
return true;
}
let ls: u64 = if extends {
0
} else {
line_begin(data, sp_lo)
};
if extends || (sum.blocks > 0 && ls < sum.last_full_end) {
if le > sum.last_full_end {
if need_lines {
sum.total_lines += count_lines(&data[sum.last_full_end as usize..le as usize]);
}
sum.last_full_end = le;
}
if !eof_empty || sum.total_matches == 0 {
sum.total_matches += 1;
sum.hits += 1;
}
false
} else {
if need_lines {
sum.total_lines += count_lines(&data[ls as usize..le as usize]);
}
sum.blocks += 1;
sum.last_full_end = le;
if !eof_empty || sum.total_matches == 0 {
sum.total_matches += 1;
sum.hits += 1;
}
false
}
}

#[inline]
pub(crate) fn is_plain_multiline_human(opts: &Options, fmt: Format, shape: Shape) -> bool {
!opts.invert && !opts.json && !opts.vimgrep && !opts.stats && !opts.passthru && !fmt.crlf && !fmt.trim && !fmt.color && !opts.only_matching && !use_heading(opts) && !fmt.show_path && !fmt.show_line && !opts.null_sep && !opts.column && !opts.byte_offset && matches!(opts.replace, None) && matches!(fmt.max_columns, None) && matches!(shape, Shape::Plain) && matches!(opts.mode, Mode::Lines)
}

#[inline]
pub(crate) fn flush_plain_multi_block(sink: &mut Bytes, data: &[u8], lo: u64, hi: u64) {
if hi > lo {
rt::push_bytes(sink, &data[lo as usize..hi as usize]);
if data[(hi - 1) as usize] != NL {
rt::push_byte(sink, NL);
}
} else {
rt::push_byte(sink, NL);
}
}

#[derive(Clone, Copy, Debug)]
pub struct PlainMultiState {
pub blocks: u64,
pub hits: u64,
pub matches: u64,
pub blk_lo: u64,
pub blk_hi: u64,
pub last_full_end: u64,
pub has_open: bool,
pub budget_hit: bool,
}

#[inline]
pub(crate) fn plain_multi_step(st: &mut PlainMultiState, sink: &mut Bytes, data: &[u8], sp_lo: u64, le: u64, limit: Option<u64>) -> bool {
if reached_limit(st.hits, limit) {
if st.has_open {
flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
st.last_full_end = st.blk_hi;
st.has_open = false;
}
st.budget_hit = true;
return true;
}
let extends: bool = st.has_open && sp_lo < st.blk_hi;
let ls: u64 = if extends {
0
} else {
line_begin(data, sp_lo)
};
if extends || (st.has_open && ls < st.blk_hi) {
if le > st.blk_hi {
st.blk_hi = le;
}
st.matches += 1;
st.hits += 1;
false
} else {
if st.has_open {
flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
st.last_full_end = st.blk_hi;
st.has_open = false;
}
st.has_open = true;
st.blk_lo = ls;
st.blk_hi = le;
st.blocks += 1;
st.matches += 1;
st.hits += 1;
false
}
}

/// Keeps the line that follows a `\n`-ending match when an empty match sits right after it (the
/// empty match the PCRE/regex loops suppress), respecting the `-m` match budget.
#[inline]
pub(crate) fn open_plain_multi_line(st: &mut PlainMultiState, data: &[u8], at: u64, limit: Option<u64>) -> bool {
if !st.has_open || at == 0 || at >= data.len() as u64 || data[(at - 1) as usize] != NL {
return false;
}
if reached_limit(st.hits, limit) {
st.budget_hit = true;
return true;
}
let ne: u64 = multiline_enclosing_end(data, at, at);
if ne > st.blk_hi {
st.blk_hi = ne;
}
st.hits += 1;
false
}

/// Same line extension for the zero-allocation summary scanner: respects `-m` and adds the kept
/// line to `total_lines` without incrementing `total_matches`.
#[inline]
pub(crate) fn open_summary_multi_line(sum: &mut MultiSummary, data: &[u8], at: u64, limit: Option<u64>, need_lines: bool) -> bool {
if sum.blocks == 0 || at == 0 || at >= data.len() as u64 || data[(at - 1) as usize] != NL {
return false;
}
if reached_limit(sum.hits, limit) {
sum.budget_hit = true;
return true;
}
let ne: u64 = multiline_enclosing_end(data, at, at);
if ne > sum.last_full_end {
if need_lines {
sum.total_lines += count_lines(&data[sum.last_full_end as usize..ne as usize]);
}
sum.last_full_end = ne;
}
sum.hits += 1;
false
}

#[inline]
pub(crate) fn pcre_try_find_multi(m: &heme_regex::PcreMatcher, data: &[u8], pos: u64, sc: &mut heme_regex::PcreScratch) -> Result<Option<heme_regex::Span>, Errno> {
Ok(match m.try_find_at_scratch(data, pos, sc) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(Errno { code: ERR_PCRE_MATCH_LIMIT }), })
}

pub(crate) fn scan_multiline_plain_human(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, sink: &mut Bytes) -> Result<FileHit, Errno> {
if data.is_empty() || budget_spent(limit) {
return Ok(FileHit { matched: false, matched_lines: 0, matches: 0, searched: data.len() as u64, bytes_printed: 0, elapsed_ns: 0 });
}
let trail_nl: bool = !opts.null_data && data[data.len() - 1] == NL;
let mut st: PlainMultiState = PlainMultiState { blocks: 0, hits: 0, matches: 0, blk_lo: 0, blk_hi: 0, last_full_end: 0, has_open: false, budget_hit: false };
match e {
Engine::Pcre { matcher, .. } => {
let mut sc: heme_regex::PcreScratch = matcher.scratch();
let mut pos: u64 = 0;
let mut has_last_ne: bool = false;
let mut last_ne_end: u64 = 0;
loop {
match pcre_try_find_multi(matcher, data, pos, &mut sc)? {
None => break,
Some(sp) => {
let hi: u64 = if sp.hi < sp.lo {
sp.lo
} else {
sp.hi
};
if sp.lo == hi {
if has_last_ne && sp.lo == last_ne_end {
if open_plain_multi_line(&mut st, data, sp.lo, limit) {
break;
}
if pos >= data.len() as u64 {
break;
}
pos += 1;
continue;
}
if sp.lo == data.len() as u64 && trail_nl {
break;
}
if plain_multi_step(&mut st, sink, data, sp.lo, multiline_enclosing_end(data, sp.lo, hi), limit) {
break;
}
let base: u64 = if hi > pos {
hi
} else {
pos
};
if base >= data.len() as u64 {
break;
}
pos = base + 1;
} else {
if plain_multi_step(&mut st, sink, data, sp.lo, multiline_enclosing_end(data, sp.lo, hi), limit) {
break;
}
has_last_ne = true;
last_ne_end = hi;
if hi > pos {
pos = hi;
} else {
if pos >= data.len() as u64 {
break;
}
pos += 1;
}
}
},
}
}
},
_ => {
let raw_spans: Vec<MSpan> = collect_multiline_spans(data, opts, e)?;
let sv = &raw_spans[..];
for k in 0..sv.len() as u64 {
if plain_multi_step(&mut st, sink, data, sv[k as usize].start, sv[k as usize].block_end, limit) {
break;
}
if sv[k as usize].opens_next && open_plain_multi_line(&mut st, data, sv[k as usize].end, limit) {
break;
}
}
},
}
if st.has_open {
flush_plain_multi_block(sink, data, st.blk_lo, st.blk_hi);
st.last_full_end = st.blk_hi;
}
let searched: u64 = if st.budget_hit && st.blocks > 0 {
st.last_full_end
} else {
data.len() as u64
};
Ok(FileHit { matched: st.blocks > 0, matched_lines: st.blocks, matches: st.matches, searched, bytes_printed: 0, elapsed_ns: 0 })
}

pub(crate) fn multiline_enclosing_end(data: &[u8], m_start: u64, m_end: u64) -> u64 {
if m_end > m_start && data[(m_end - 1) as usize] == NL {
m_end
} else {
let nl: u64 = rt::bytes::find_byte(data, m_end, data.len() as u64, NL);
if nl < data.len() as u64 {
nl + 1
} else {
data.len() as u64
}
}
}

/// Whether the non-empty span `[sp_lo, sp_hi)` ends on a line terminator and an empty match follows
/// it (O(1) anchored check), so the next line belongs to the same matched block when `-m` allows.
#[inline]
pub(crate) fn regex_span_opens_next_line(m: &heme_regex::Matcher, data: &[u8], sp_lo: u64, sp_hi: u64) -> bool {
sp_hi > sp_lo && sp_hi < data.len() as u64 && data[(sp_hi - 1) as usize] == NL && heme_regex::matches_empty_at(m, data, sp_hi)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MultiCfg {
pub(crate) collect: bool,
pub(crate) bool_only: bool,
pub(crate) pure_count: bool,
pub(crate) need_lines: bool,
pub(crate) limit: Option<u64>,
}

pub(crate) fn multi_emit(data: &[u8], cfg: MultiCfg, lo: u64, hi: u64, sum: &mut MultiSummary, out: &mut Vec<MSpan>) -> bool {
if cfg.collect {
// Reuse the previous span's enclosing line end when `[lo, hi)` stays strictly before it:
// `prev.end <= lo <= hi < prev.block_end` guarantees no `NL` lies in `prev.end..hi`, so
// `multiline_enclosing_end` would scan the same suffix and return `prev.block_end`.
let block_end: u64 = if !out.is_empty() && out[out.len() - 1].end <= lo && hi < out[out.len() - 1].block_end {
out[out.len() - 1].block_end
} else {
multiline_enclosing_end(data, lo, hi)
};
out.push(MSpan { start: lo, end: hi, block_end, opens_next: false });
return false;
}
if cfg.bool_only {
*sum = MultiSummary { blocks: 1, total_lines: 1, total_matches: 1, last_full_end: data.len() as u64, budget_hit: false, hits: 0 };
return true;
}
if cfg.pure_count {
sum.total_matches += 1;
return false;
}
multi_summary_push(sum, data, lo, hi, multiline_enclosing_end(data, lo, hi), cfg.limit, cfg.need_lines)
}

pub(crate) fn scan_multiline_core(data: &[u8], opts: &Options, e: &Engine, cfg: MultiCfg, sum: &mut MultiSummary, out: &mut Vec<MSpan>) -> Result<(), Errno> {
if data.is_empty() || budget_spent(cfg.limit) {
return Ok(());
}
let trail_nl: bool = !opts.null_data && data[data.len() - 1] == NL;
match e {
Engine::Pcre { matcher, .. } => {
if cfg.bool_only {
let hit_m: bool = match matcher.try_has_multiline_match(data, trail_nl) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(Errno { code: ERR_PCRE_MATCH_LIMIT }), };
if hit_m {
*sum = MultiSummary { blocks: 1, total_lines: 1, total_matches: 1, last_full_end: data.len() as u64, budget_hit: false, hits: 0 };
}
return Ok(());
}
if cfg.pure_count {
let mut mcnt: u64 = match matcher.try_count_all(data, true) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(Errno { code: ERR_PCRE_MATCH_LIMIT }), };
if mcnt == 0 && !trail_nl {
let hit_eof: bool = match matcher.try_has_multiline_match(data, false) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(Errno { code: ERR_PCRE_MATCH_LIMIT }), };
if hit_eof {
mcnt = 1;
}
}
let bcnt: u64 = if mcnt > 0 {
1
} else {
0
};
*sum = MultiSummary { blocks: bcnt, total_lines: bcnt, total_matches: mcnt, last_full_end: data.len() as u64, budget_hit: false, hits: 0 };
return Ok(());
}
let mut sc: heme_regex::PcreScratch = matcher.scratch();
let mut pos: u64 = 0;
let mut has_last_ne: bool = false;
let mut last_ne_end: u64 = 0;
loop {
match pcre_try_find_multi(matcher, data, pos, &mut sc)? {
None => break,
Some(sp) => {
let hi: u64 = if sp.hi < sp.lo {
sp.lo
} else {
sp.hi
};
if sp.lo == hi {
if has_last_ne && sp.lo == last_ne_end {
if cfg.collect {
if !out.is_empty() && sp.lo == out[out.len() - 1].end && sp.lo > 0 && sp.lo < data.len() as u64 && data[(sp.lo - 1) as usize] == NL {
let at_4__ = out.len() - 1;
out[at_4__].opens_next = true;
}
} else if open_summary_multi_line(sum, data, sp.lo, cfg.limit, cfg.need_lines) {
break;
}
if pos >= data.len() as u64 {
break;
}
pos += 1;
continue;
}
if sp.lo == data.len() as u64 && trail_nl {
break;
}
if multi_emit(data, cfg, sp.lo, hi, sum, out) {
break;
}
let base: u64 = if hi > pos {
hi
} else {
pos
};
if base >= data.len() as u64 {
break;
}
pos = base + 1;
} else {
if multi_emit(data, cfg, sp.lo, hi, sum, out) {
break;
}
has_last_ne = true;
last_ne_end = hi;
if hi > pos {
pos = hi;
} else {
if pos >= data.len() as u64 {
break;
}
pos += 1;
}
}
},
}
};
Ok(())
},
Engine::Regex { matcher, has_lazy, .. } => {
let q: &str = if opts.patterns.len() == 1 {
&opts.patterns[0]
} else {
&opts.query
};
let need_pike: bool = *has_lazy || matches!(opts.replace, Some(_)) || opts.patterns.len() > 1 || (!opts.fixed && pattern_needs_pike_spans(q));
let spans: Vec<heme_regex::Span> = if need_pike {
heme_regex::pike_find_all_bytes_raw(matcher, data)
} else {
heme_regex::find_all_bytes_raw(matcher, data)
};
if cfg.pure_count {
let mut mcnt: u64 = 0;
let mut saw_eof_empty: bool = false;
for k in 0..spans.len() as u64 {
let sp: heme_regex::Span = spans[k as usize];
if sp.lo == sp.hi && sp.lo == data.len() as u64 {
if !trail_nl {
saw_eof_empty = true;
}
continue;
}
mcnt += 1;
}
if mcnt == 0 && saw_eof_empty {
mcnt = 1;
}
let bcnt: u64 = if mcnt > 0 {
1
} else {
0
};
*sum = MultiSummary { blocks: bcnt, total_lines: bcnt, total_matches: mcnt, last_full_end: data.len() as u64, budget_hit: false, hits: 0 };
return Ok(());
}
for k in 0..spans.len() as u64 {
let sp: heme_regex::Span = spans[k as usize];
if sp.lo == sp.hi && sp.lo == data.len() as u64 && trail_nl {
continue;
}
if multi_emit(data, cfg, sp.lo, sp.hi, sum, out) {
break;
}
if regex_span_opens_next_line(matcher, data, sp.lo, sp.hi) {
if cfg.collect {
let at_7__ = out.len() - 1;
out[at_7__].opens_next = true;
} else if open_summary_multi_line(sum, data, sp.hi, cfg.limit, cfg.need_lines) {
break;
}
}
}
Ok(())
},
Engine::Literal { needle, fold, fold_needle, .. } => {
let nv = needle;
if nv.is_empty() {
let mut pos: u64 = 0;
while pos <= data.len() as u64 {
if pos == data.len() as u64 && trail_nl {
break;
}
if multi_emit(data, cfg, pos, pos, sum, out) {
break;
}
if pos >= data.len() as u64 {
break;
}
pos += 1;
}
} else if *fold && !query_no_unicode(opts) && let Some(fnd) = fold_needle {
let mut pos: u64 = 0;
while pos < data.len() as u64 {
match find_uni_fold(data, pos, data.len() as u64, fnd) {
None => break,
Some(sp) => {
if !opts.word || word_ok(data, sp.start, sp.end) {
if multi_emit(data, cfg, sp.start, sp.end, sum, out) {
break;
}
pos = if sp.end > pos {
sp.end
} else {
pos + 1
};
} else {
let dec: DecodedScalar = decode_utf8_at(data, sp.start);
pos = sp.start + (if dec.width > 0 {
dec.width
} else {
1
});
}
},
}
}
} else {
let probe: LitScanProbe = make_lit_probe(nv, *fold);
let mut pos: u64 = 0;
while (pos + nv.len() as u64) <= data.len() as u64 {
let hit: u64 = find_lit_probe(data, pos, data.len() as u64, nv, *fold, probe);
if hit >= data.len() as u64 {
break;
}
let end: u64 = hit + nv.len() as u64;
if !opts.word || word_ok(data, hit, end) {
if multi_emit(data, cfg, hit, end, sum, out) {
break;
}
pos = end;
} else {
pos = hit + 1;
}
}
}
if cfg.pure_count && sum.total_matches > 0 {
sum.blocks = 1;
sum.total_lines = 1;
sum.last_full_end = data.len() as u64;
};
Ok(())
},
Engine::Literals { .. } => Ok(()),
}
}

/// Zero-allocation multiline summary scanner for `-c`, `--count-matches`, `-l`,
/// `--files-without-match`, and `-q` (when `!opts.invert && !opts.json`).
pub(crate) fn scan_multiline_summary(data: &[u8], opts: &Options, e: &Engine, shape: Shape, limit: Option<u64>, track_stats: bool) -> Result<MultiSummary, Errno> {
let mut sum: MultiSummary = MultiSummary { blocks: 0, hits: 0, total_lines: 0, total_matches: 0, last_full_end: 0, budget_hit: false };
let mut out: Vec<MSpan> = Vec::new();
let cfg: MultiCfg = MultiCfg { collect: false, bool_only: !track_stats && matches!(limit, Some(1)) && (matches!(shape, Shape::Quiet) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)), pure_count: !track_stats && matches!(limit, None), need_lines: track_stats || !matches!(opts.mode, Mode::Count), limit };
scan_multiline_core(data, opts, e, cfg, &mut sum, &mut out)?;
Ok(sum)
}

/// Collects every non-overlapping raw byte match span over whole buffer `data` for `e`, each with
/// its own line end ([[MSpan.block_end]]) and whether an empty match opens the next line.
pub(crate) fn collect_multiline_spans(data: &[u8], opts: &Options, e: &Engine) -> Result<Vec<MSpan>, Errno> {
let mut sum: MultiSummary = MultiSummary { blocks: 0, hits: 0, total_lines: 0, total_matches: 0, last_full_end: 0, budget_hit: false };
let mut out: Vec<MSpan> = Vec::new();
let cfg: MultiCfg = MultiCfg { collect: true, bool_only: false, pure_count: false, need_lines: false, limit: None };
scan_multiline_core(data, opts, e, cfg, &mut sum, &mut out)?;
Ok(out)
}

/// A tail match may depend on bytes outside the line. Keep only the part inside
/// the body. An empty match just before a NUL counts even when the search
/// slice ends there; only the original buffer end excludes an empty match.
pub(crate) fn tail_line_spans(data: &[u8], lo: u64, te: u64, buffer_end: u64, e: &Engine) -> Result<Vec<Submatch>, Errno> {
let mut subs: Vec<Submatch> = Vec::new();
let mut pos: u64 = lo;
while pos <= te {
let hit: Option<heme_regex::Span> = match e {
Engine::Regex { matcher, .. } => matcher.find_bytes_at(data, pos),
Engine::Pcre { matcher, .. } => match matcher.try_find_at(data, pos) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(Errno { code: ERR_PCRE_MATCH_LIMIT }), },
_ => None,
};
let Some(sp) = hit else {
break;
};
if sp.lo > te || sp.lo == buffer_end {
break;
}
let end: u64 = te.min(sp.lo.max(sp.hi));
if end > sp.lo || (sp.lo == sp.hi && (subs.is_empty() || subs[subs.len() - 1].end != sp.lo - lo)) {
subs.push(Submatch { start: sp.lo - lo, end: end - lo });
}
if sp.hi > te {
break;
}
pos = if end > sp.lo {
end
} else {
sp.lo + 1
};
}
Ok(subs)
}

/// One record's non-overlapping match spans, relative to the record. `Engine.Literals` has no
/// multiline span walker, so its record is scanned line by line and the spans merged; every other
/// engine walks the record as one haystack.
pub(crate) fn record_spans(rec: &[u8], opts: &Options, e: &Engine, want: bool) -> Result<Vec<Submatch>, Errno> {
assert!(!opts.invert);
if rec.is_empty() {
// An empty record is one empty line: the pattern alone decides, and a hit is the record's
// single zero-width span, so `--count-matches ''` counts one per empty record.
return Ok(if empty_record_matches(opts, e)? {
vec![Submatch { start: 0, end: 0 }]
} else {
Vec::new()
});
}
let is_lits: bool = matches!(e, Engine::Literals { .. });
if is_lits {
let sc: Scan = scan_block(rec, opts, e, None, true)?;
if !want {
for i in 0..sc.lines.len() as u64 {
if !sc.lines[i as usize].matches.is_empty() {
return Ok(vec![Submatch { start: 0, end: 0 }]);
}
}
return Ok(Vec::new());
}
let mut out: Vec<Submatch> = Vec::new();
for i in 0..sc.lines.len() as u64 {
let lstart: u64 = sc.lines[i as usize].start;
for k in 0..sc.lines[i as usize].matches.len() as u64 {
let sm: Submatch = sc.lines[i as usize].matches[k as usize];
out.push(Submatch { start: lstart + sm.start, end: lstart + sm.end });
}
}
return Ok(out);
}
let spans: Vec<MSpan> = collect_multiline_spans(rec, opts, e)?;
if !want {
return Ok(if !spans.is_empty() {
vec![Submatch { start: 0, end: 0 }]
} else {
Vec::new()
});
}
let mut out: Vec<Submatch> = Vec::with_capacity(spans.len());
for k in 0..spans.len() as u64 {
out.push(Submatch { start: spans[k as usize].start, end: spans[k as usize].end });
}
Ok(out)
}

pub(crate) fn scan_records_impl(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool, do_invert: bool) -> Result<Scan, Errno> {
if opts.invert {
let mut pos_opts: Options = copy_options(opts);
pos_opts.invert = false;
return scan_records_pos(data, &pos_opts, e, limit, spans, do_invert);
}
scan_records_pos(data, opts, e, limit, spans, do_invert)
}

pub(crate) fn scan_records_pos(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool, do_invert: bool) -> Result<Scan, Errno> {
let mut lines: Vec<LineMatch> = Vec::new();
if data.is_empty() {
return Ok(Scan { lines, binary: false });
}
let mut at: u64 = 0;
let mut number: u64 = 1;
while at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, 0);
let has_term = end < data.len() as u64;
let full_end = if has_term {
end + 1
} else {
end
};
let subs = record_spans(&data[at as usize..end as usize], opts, e, spans)?;
let hit = if do_invert {
subs.is_empty()
} else {
!subs.is_empty()
};
if hit {
let mut kept = if do_invert {
Vec::new()
} else {
subs
};
if !do_invert && spans {
trim_eof_empty_span(&mut kept, end - at, has_term);
}
lines.push(LineMatch { number, start: at, text_end: end, full_end, matches: kept });
if reached_limit(lines.len() as u64, limit) {
break;
}
}
if !has_term {
break;
}
at = full_end;
number = number + 1;
}
Ok(Scan { lines, binary: false })
}

/// Scans one `--null-data` buffer record by record: each record is its own haystack, so its inner
/// newlines never split it. Returns one [[LineMatch]] per matching record (its byte range is the
/// whole record, terminator included), honouring `-v` and the `-m` budget.
pub fn scan_records(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
scan_records_impl(data, opts, e, limit, spans, opts.invert)
}

/// Positive-only [[scan_records]] (ignores `opts.invert` without cloning `Options`).
pub fn scan_records_positive(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
scan_records_impl(data, opts, e, limit, spans, false)
}

/// Groups raw multiline spans into coalesced whole-line [[MultiBlock]]s, computing 1-based line
/// numbers, `-c` step counts, and `-m` block budgets in one linear pass.
pub(crate) fn build_multi_scan(data: &[u8], spans: &[MSpan], limit: Option<u64>, apply_limit: bool) -> MultiScan {
let mut blocks: Vec<MultiBlock> = Vec::new();
let mut c_steps: u64 = 0;
let mut limit_hits: u64 = 0;
let mut total_lines: u64 = 0;
let mut total_matches: u64 = 0;
let mut prev_c_end: u64 = 0;
let mut counted_at: u64 = 0;
let mut cur_line: u64 = 1;
let budget_hit: bool = 'find_17: { for i in 0..spans.len() as u64 {
let sp: MSpan = spans[i as usize];
let eof_empty: bool = sp.start == sp.end && sp.start == data.len() as u64;
let le: u64 = sp.block_end;
let nb: u64 = blocks.len() as u64;
let extends: bool = nb > 0 && sp.start < blocks[(nb - 1) as usize].full_end;
if apply_limit && reached_limit(limit_hits, limit) && !(extends && sp.end <= blocks[(nb - 1) as usize].full_end) {
break 'find_17 true;
}
let ls: u64 = if extends {
0
} else {
line_begin(data, sp.start)
};
if extends || (nb > 0 && ls < blocks[(nb - 1) as usize].full_end) {
let bidx: u64 = nb - 1;
let old_end: u64 = blocks[bidx as usize].full_end;
let bstart: u64 = blocks[bidx as usize].start;
if le > old_end {
let added_lines: u64 = count_lines(&data[old_end as usize..le as usize]);
blocks[bidx as usize].full_end = le;
blocks[bidx as usize].line_count += added_lines;
total_lines += added_lines;
}
if !eof_empty && sp.start < blocks[bidx as usize].full_end {
blocks[bidx as usize].subs.push(Submatch { start: sp.start - bstart, end: sp.end - bstart });
total_matches += 1;
limit_hits += 1;
if sp.start >= prev_c_end {
c_steps += 1;
prev_c_end = le;
}
}
} else {
if ls > counted_at {
cur_line += count_byte_avx2(&data[counted_at as usize..ls as usize], NL);
counted_at = ls;
}
let lc: u64 = count_lines(&data[ls as usize..le as usize]);
let mut subs: Vec<Submatch> = Vec::new();
if !eof_empty && sp.start < le {
subs.push(Submatch { start: sp.start - ls, end: sp.end - ls });
total_matches += 1;
limit_hits += 1;
if sp.start >= prev_c_end {
c_steps += 1;
prev_c_end = le;
}
} else if c_steps == 0 {
c_steps = 1;
prev_c_end = le;
limit_hits += 1;
}
blocks.push(MultiBlock { start: ls, full_end: le, first_line: cur_line, line_count: lc, subs });
total_lines += lc;
}
if sp.opens_next && !blocks.is_empty() {
if apply_limit && reached_limit(limit_hits, limit) {
break 'find_17 true;
}
let bidx: u64 = blocks.len() as u64 - 1;
let old_end: u64 = blocks[bidx as usize].full_end;
let ne: u64 = multiline_enclosing_end(data, sp.end, sp.end);
if ne > old_end {
let added_lines: u64 = count_lines(&data[old_end as usize..ne as usize]);
blocks[bidx as usize].full_end = ne;
blocks[bidx as usize].line_count += added_lines;
total_lines += added_lines;
}
limit_hits += 1;
}
}
false
 };
MultiScan { blocks, c_steps, total_lines, total_matches, budget_hit }
}
