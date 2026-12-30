//! `pkg/csv/simd.blood`.
use crate::*;

pub(crate) const ALL: u64 = 0xffff_ffff_ffff_ffff;

// Packed per-block flags in `flags: u64` (bit 1: prev_sep, 2: prev_cr, 3: prev_all_cr,
// 4: carry_quoted, 5: carry_esc). Bit positions are shared with `count.blood` and `stream.blood`.
pub(crate) const F_SEP: u64 = 2;

pub(crate) const F_PCR: u64 = 4;

pub(crate) const F_ACR: u64 = 8;

pub(crate) const F_CQUOTED: u64 = 16;

pub(crate) const F_CESC: u64 = 32;

/// Quote state carried across a 64-byte structural block boundary.
#[derive(Clone, Copy, Debug)]
pub(crate) enum QuoteCarry {
Closed,
Inside,
AfterClose,
}

/// Raw structural masks of one 64-byte block before quote parity.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BlockMasks {
pub(crate) delim: u64,
pub(crate) quote: u64,
pub(crate) lf: u64,
pub(crate) cr: u64,
}

/// Result of one 64-byte structural quote-parity step (72 B, intentionally non-Copy).
#[derive(Clone, Debug)]
pub(crate) struct QuoteBlock {
pub(crate) in_q: u64,
pub(crate) q_open: u64,
pub(crate) real_delim: u64,
pub(crate) real_lf: u64,
pub(crate) real_cr: u64,
pub(crate) real_sep: u64,
pub(crate) after_q_close: u64,
pub(crate) esc_mask: u64,
pub(crate) next: QuoteCarry,
}

/// Inline 64-bit cumulative quote-parity XOR (`prefix_xor(q) ^ prev`) in pure GPR ALU.
/// Avoids an out-of-line `+pclmul` call and `vzeroupper` clobber per 64-byte quoted block.
#[inline(always)]
pub(crate) fn prefix_xor_carry(q: u64, prev: u64) -> u64 {
let mut p = q ^ (q << 1);
p ^= p << 2;
p ^= p << 4;
p ^= p << 8;
p ^= p << 16;
(p ^ (p << 32)) ^ prev
}

/// Record-break mask collapsing each CRLF pair (including a CR carried from lane 63) to its CR.
#[inline]
pub(crate) fn newline_mask(lf: u64, cr: u64, prev_cr: u64) -> u64 {
cr | (lf & !((cr << 1) | prev_cr))
}

/// Upper block-start bound for skipping interior 64-byte blocks of one field.
#[inline]
pub(crate) fn skip_cap_end(field_start: u64, stop_lim: u64, field_lim: u64) -> u64 {
if stop_lim > field_start && stop_lim - field_start > field_lim {
field_start + field_lim
} else {
stop_lim
}
}

/// Attach `F_CQUOTED` and `F_CESC` when the last field in a 64-byte block remains open.
/// Caller guarantees `field_start >= base`.
#[inline]
pub(crate) fn tail_carry_flags(nf_tail: u64, field_start: u64, base: u64, q_open: u64, esc_mask: u64) -> u64 {
let srel = field_start.wrapping_sub(base);
if srel >= 64 {
return nf_tail;
}
let nf = nf_tail | ((q_open.wrapping_shr(srel as u32) & 1) << 4);
if (esc_mask & ALL.wrapping_shl(srel as u32)) != 0 {
nf | F_CESC
} else {
nf
}
}

/// Opening quotes must follow a separator or close (escape pair), and closes must precede a
/// separator or quote. Any fault hands the record to the exact grammar for dialect rules.
#[inline(always)]
pub(crate) fn quote_faults(opens: u64, separators: u64, start_sep: u64, after_close: u64) -> u64 {
let after_sep = (separators << 1) | start_sep;
(opens & !(after_sep | after_close)) | (after_close & !(separators | opens))
}

#[inline(always)]
pub(crate) fn plain_quotes(q: u64, separators: u64, start_sep: u64, strict: bool) -> bool {
q == 0 || (!strict && (q & ((separators << 1) | start_sep)) == 0)
}

#[inline]
pub(crate) fn take_quoted_newlines(rem: &mut u64, before: u64) -> u64 {
let hit = *rem & before;
*rem ^= hit;
hit.count_ones() as u64
}

#[inline]
pub(crate) fn block_masks_of(v: U8x64, dch: u8, qch: u8) -> BlockMasks {
BlockMasks { delim: v.eq(U8x64::splat(dch)).bitmask(), quote: v.eq(U8x64::splat(qch)).bitmask(), lf: v.eq(U8x64::splat(b'\n')).bitmask(), cr: v.eq(U8x64::splat(b'\r')).bitmask() }
}

/// Shared 64-byte structural quote-parity step: prefix-XOR with typed carry, open/close and
/// escape-doubling masks, and outside-quote delimiter/newline masks.
#[inline(always)]
pub(crate) fn quote_block_step(m: BlockMasks, carry: QuoteCarry) -> QuoteBlock {
let in_q = prefix_xor_carry(m.quote, if matches!(carry, QuoteCarry::Inside) {
ALL
} else {
0
});
let unquoted = !in_q;
let q_open = m.quote & in_q;
let q_close = m.quote & unquoted;
let real_delim = m.delim & unquoted;
let real_lf = m.lf & unquoted;
let real_cr = m.cr & unquoted;
let after_q_close = (q_close << 1) | (if matches!(carry, QuoteCarry::AfterClose) {
1
} else {
0
});
let next: QuoteCarry = if (in_q >> 63) != 0 {
QuoteCarry::Inside
} else if (q_close >> 63) != 0 {
QuoteCarry::AfterClose
} else {
QuoteCarry::Closed
};
QuoteBlock { in_q, q_open, real_delim, real_lf, real_cr, real_sep: real_delim | real_lf | real_cr, after_q_close, esc_mask: q_open & after_q_close, next }
}

pub(crate) fn next_after_nl_masks(data: &[u8], lf: u64, cr: u64, sbit: u64, stop: u64) -> u64 {
if ((cr >> (sbit & 63)) & 1) == 0 {
stop.wrapping_add(1)
} else if sbit < 63 {
stop.wrapping_add(1).wrapping_add(((lf >> (sbit.wrapping_add(1) & 63)) & 1))
} else {
skip_cr(data, stop)
}
}

/// Precompute the 64-bit CRLF mask once per block for branchless `stop + 1 + ((crlf >> bit) & 1)`.
#[inline(always)]
pub(crate) fn crlf_mask(data: &[u8], base: u64, real_lf: u64, real_cr: u64) -> u64 {
if real_cr == 0 {
return 0;
}
let m = real_cr & (real_lf >> 1);
if (real_cr >> 63) != 0 && data.len() > 64 && base < data.len() as u64 - 64 && data[(base + 64) as usize] == b'\n' {
return m | (ALL << 63);
}
m
}

/// Skip interior 64-byte blocks of an unquoted field in non-strict mode (`data.len() >= 64`).
#[inline]
pub(crate) fn skip_plain_loose(data: &[u8], start_base: u64, cap_end: u64, dch: u8) -> u64 {
let max_base = data.len() as u64 - 64;
let mut base = start_base;
while base <= cap_end && base <= max_base {
let v = U8x64::load(data, base as usize);
if (v.eq(U8x64::splat(dch)) | v.eq(U8x64::splat(b'\n')) | v.eq(U8x64::splat(b'\r'))).any() {
return base;
}
base += 64;
}
base
}

/// Skip interior 64-byte blocks of an unquoted field in strict mode (`data.len() >= 64`).
#[inline]
pub(crate) fn skip_plain_64(data: &[u8], start_base: u64, cap_end: u64, dch: u8, qch: u8) -> u64 {
let max_base = data.len() as u64 - 64;
let mut base = start_base;
while base <= cap_end && base <= max_base {
let v = U8x64::load(data, base as usize);
if (v.eq(U8x64::splat(dch)) | v.eq(U8x64::splat(b'\n')) | v.eq(U8x64::splat(b'\r')) | v.eq(U8x64::splat(qch))).any() {
return base;
}
base += 64;
}
base
}

/// Skip interior 64-byte blocks of a quoted field without line tracking (`data.len() >= 64`).
#[inline]
pub(crate) fn skip_quoted_raw(data: &[u8], start_base: u64, cap_end: u64, qch: u8) -> u64 {
let max_base = data.len() as u64 - 64;
let mut base = start_base;
while base <= cap_end && base <= max_base {
if U8x64::load(data, base as usize).eq(U8x64::splat(qch)).any() {
return base;
}
base += 64;
}
base
}

/// Skip interior 64-byte blocks of a quoted field (`stop_lim <= data.len() - 64`).
#[inline]
pub(crate) fn skip_quoted_64(data: &[u8], start_base: u64, field_start: u64, stop_lim: u64, field_lim: u64, qch: u8, prev_all_cr_in: u64, track_lines: bool) -> (u64, u64, u64) {
let cap_end = skip_cap_end(field_start, stop_lim, field_lim);
if !track_lines {
return (skip_quoted_raw(data, start_base, cap_end, qch), 0, 0);
}
let max_base = data.len() as u64 - 64;
let mut base = start_base;
let mut lines: u64 = 0;
let mut prev_all_cr = prev_all_cr_in;
while base <= cap_end && base <= max_base {
let v = U8x64::load(data, base as usize);
if v.eq(U8x64::splat(qch)).any() {
return (base, lines, prev_all_cr);
}
let lfv = v.eq(U8x64::splat(b'\n'));
let crv = v.eq(U8x64::splat(b'\r'));
if (lfv | crv).any() {
let cr = crv.bitmask();
lines += newline_mask(lfv.bitmask(), cr, prev_all_cr).count_ones() as u64;
prev_all_cr = cr >> 63;
} else {
prev_all_cr = 0;
}
base += 64;
}
(base, lines, prev_all_cr)
}

#[inline]
pub(crate) fn emit_quoted_run<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, base: u64, q_open: u64, mask: u64, start: u64) -> u64 {
let mut d = mask;
let mut at = start;
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
let qbit = (q_open >> (at.wrapping_sub(base) & 63)) & 1;
let qk: Quoting = if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
};
emit_clamped(sink, data, o, at.wrapping_add(qbit), stop.wrapping_sub(qbit), qk);
at = stop.wrapping_add(1);
}
at
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Unescape {
Raw,
Decode,
}

#[inline]
pub(crate) fn unescape_mode<S: FieldSink>(sink: &S) -> Unescape {
if sink.unescape() {
Unescape::Decode
} else {
Unescape::Raw
}
}

#[inline]
pub(crate) fn emit_field_esc<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, qbit: u64, ebits: u64, shift: u64, unesc: Unescape, scratch: &mut [u8]) {
if matches!(unesc, Unescape::Decode) && ebits != 0 {
emit_escaped_drop64(sink, data, o, start, end, ebits >> (shift & 63), scratch);
} else {
let qk: Quoting = if ebits != 0 {
Quoting::Escaped
} else if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
};
emit_clamped(sink, data, o, start, end, qk);
}
}

#[inline]
pub(crate) fn emit_escaped_run<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, base: u64, q_open: u64, esc_mask: u64, mask: u64, start: u64, unesc: Unescape, scratch: &mut [u8]) -> u64 {
let mut d = mask;
let mut at = start;
let mut rem = esc_mask & (ALL << (start.wrapping_sub(base) & 63));
while d != 0 {
let sbit = d.trailing_zeros() as u64 & 63;
d = rt::u64_::clear_lowest(d);
let stop = base.wrapping_add(sbit);
let frel = at.wrapping_sub(base) & 63;
let ebits = rem & rt::u64_::mask_below(sbit);
rem ^= ebits;
let qbit = q_open.wrapping_shr(frel as u32) & 1;
emit_field_esc(sink, data, o, at.wrapping_add(qbit), stop.wrapping_sub(qbit), qbit, ebits, frel.wrapping_add(1), unesc, scratch);
at = stop.wrapping_add(1);
}
at
}

#[inline]
pub(crate) fn push_pending_span<P: Pending>(pending: &mut P, start: u64, stop: u64, qbit: u64, esc: u64) {
let quoting: Quoting = if qbit == 0 {
Quoting::Plain
} else if esc != 0 {
Quoting::Escaped
} else {
Quoting::Quoted
};
pending.push(FieldSpan { start: start.wrapping_add(qbit), end: stop.wrapping_sub(qbit), quoting });
}

/// Shift a cold-row error by `base_offset`, adding the lazy line at `row_start` only on failure.
#[cold]
pub(crate) fn cold_step_error(data: &[u8], row_start: u64, base_offset: u64, lazy_origin: Option<LineOrigin>, e: Error) -> Error {
let shifted = e.shifted(base_offset);
match lazy_origin {
Some(origin) => shift_err_line(shifted, line_at(data, origin.at, origin.line, row_start)),
None => shifted,
}
}

/// Complete one cold/tail row starting at `field_start`. At EOF, emits directly to `sink`.
/// For `StreamState` (`eof = false`), buffers in `pending` and flushes only if complete.
#[cold]
pub(crate) fn finish_cold_step<S: FieldSink, P: Pending + FieldSink>(data: &[u8], row_start: u64, field_start: u64, row_fields: u64, line: u64, track_lines: bool, plan: &ScanPlan, o: Options, unesc: Unescape, pending: &mut P, sink: &mut S, scratch: &mut [u8], overflow: &mut Vec<u8>) -> Result<Option<Row>, Error> {
let ex = if field_start > row_start {
count_newlines(data, row_start, field_start)
} else {
0
};
let lazy: Option<LineOrigin> = if track_lines {
None
} else {
Some(plan.origin)
};
if !pending.buffered() {
let cold_line = if track_lines {
line
} else {
0
};
let r_raw: Row = finish_one_cold_row(data, field_start, row_fields, cold_line + ex, o, sink, unesc, scratch, overflow).map_err(|e| cold_step_error(data, row_start, plan.base_offset, lazy, e))?;
let r = if track_lines {
r_raw
} else {
Row { next: r_raw.next, fields: r_raw.fields, line: 0 }
};
FieldSink::on_row(sink, r);
return Ok(Some(r));
}
let r: Row = match finish_one_cold_row(data, field_start, row_fields, line + ex, o, pending, Unescape::Raw, scratch, overflow) { Ok(v) => v, Err(Error::UnclosedQuote { .. }) => {
Pending::clear(pending);
return Ok(None);
}, Err(e) => {
Pending::clear(pending);
return Err(cold_step_error(data, row_start, plan.base_offset, lazy, e));
}, };
if !row_is_complete(data, r.next, o, false) {
Pending::clear(pending);
return Ok(None);
}
flush_buf(pending, sink, data, o, unesc, scratch, overflow);
FieldSink::on_row(sink, r);
Ok(Some(r))
}

/// Drain complete rows through the exact grammar from `start.consumed` until EOF or `batch_full`.
#[cold]
pub(crate) fn drain_cold_rows<S: FieldSink, L: LinePolicy, P: Pending + FieldSink>(data: &[u8], start: PrefixResult, batch_rows: u64, lines: &L, plan: &mut ScanPlan, o: Options, unesc: Unescape, pending: &mut P, sink: &mut S, scratch: &mut [u8], overflow: &mut Vec<u8>) -> Result<PrefixResult, Error> {
let track_lines = LinePolicy::enabled(lines);
let mut res = start;
while res.consumed < data.len() as u64 {
let at = res.consumed;
match finish_cold_step(data, at, at, 0, res.line, track_lines, plan, o, unesc, pending, sink, scratch, overflow)? {
Some(r) => {
res = PrefixResult { consumed: r.next, rows: res.rows + 1, fields: res.fields + r.fields, line: r.line };
if batch_full(batch_rows, res.rows, res.fields) {
plan.blk_valid = false;
return Ok(res);
}
},
None => break,
}
}
Ok(res)
}

/// The one linear 64-byte SIMD CSV scanner behind [[scan_all]], [[fold_all]], batched
/// [[for_each_row]]/[[scan_rows]]/[[fold_rows]], single-row [[Cursor.scan_row]], and chunked
/// [[StreamReader]]. Shape, buffering, and line policy arrive as types so each caller
/// monomorphizes with no dynamic dispatch or mode test inside the 64-byte block.
// Offsets and limits are bounded by `data.len()` and `is_bad_opts` before entering the loop.
pub(crate) fn scan_core<S: FieldSink, L: LinePolicy, B: BatchSpan, P: Pending + FieldSink>(data: &[u8], sink: &mut S, plan: &mut ScanPlan, o: Options, unesc: Unescape, ubuf: &mut UnescBuf, lines: &L, batch: &B, pending: &mut P) -> Result<PrefixResult, Error> {
let eof = !pending.buffered();
let batch_rows = batch.rows();
let stepped = batch_rows != 0;
let track_lines = LinePolicy::enabled(lines);
let do_unesc = matches!(unesc, Unescape::Decode);
let start_at = plan.start_at;
let mut line: u64 = if track_lines {
plan.start_line
} else {
0
};
let n = data.len() as u64;
if !eof {
Pending::clear(pending);
}
if start_at >= n {
return Ok(PrefixResult { consumed: start_at, rows: 0, fields: 0, line });
}
let scratch = if do_unesc {
if (ubuf.scratch.len() as u64) < SCRATCH_INIT {
grow_scratch(&mut ubuf.scratch, SCRATCH_INIT);
}
&mut ubuf.scratch[..SCRATCH_INIT as usize]
} else {
&mut ubuf.scratch[..0]
};
let min_len: u64 = if eof {
64
} else {
65
};
if n < min_len || is_bad_opts(n, o) || (stepped && start_at > n.wrapping_sub(64)) {
let init = PrefixResult { consumed: start_at, rows: 0, fields: 0, line };
return drain_cold_rows(data, init, batch_rows, lines, plan, o, unesc, pending, sink, scratch, &mut ubuf.overflow);
}
let dch = o.delimiter;
let qch = o.quote;
let strict = o.strict_quotes;
let stop_lim = n.wrapping_sub(min_len);
let field_lim = o.max_field_bytes.wrapping_sub(64);
let cols_lim = o.max_fields_per_row.wrapping_sub(65);
let one: u64 = 1;
let mut blk = plan.blk;
let mut use_cached_first = stepped && plan.blk_valid;
let mut base: u64 = if use_cached_first {
blk.base
} else {
start_at
};
let mut row_start = start_at;
let mut field_start = start_at;
let mut row_fields: u64 = 0;
let mut extra: u64 = 0;
let mut rows: u64 = 0;
let mut total_fields: u64 = 0;
let mut flags: u64 = F_SEP;
let mut carry: QuoteCarry = QuoteCarry::Closed;
loop {
let mut hit_cold = false;
while base <= stop_lim {
if row_fields > cols_lim {
hit_cold = true;
break;
}
if base > field_start {
let span = base.wrapping_sub(field_start);
if span > field_lim {
hit_cold = true;
break;
}
if span >= 64 {
if matches!(carry, QuoteCarry::Inside) {
let (nb, add_l, nacr) = skip_quoted_64(data, base, field_start, stop_lim, field_lim, qch, (flags >> 3) & 1, track_lines);
if nb != base {
if track_lines {
if eof {
line = line.wrapping_add(add_l);
} else {
extra = extra.wrapping_add(add_l);
}
}
flags = (flags & (F_CQUOTED | F_CESC)) | (nacr << 3);
base = nb;
if base > stop_lim || base.wrapping_sub(field_start) > field_lim {
continue;
}
}
} else if matches!(carry, QuoteCarry::Closed) {
let cap = skip_cap_end(field_start, stop_lim, field_lim);
let nb = if strict {
skip_plain_64(data, base, cap, dch, qch)
} else {
skip_plain_loose(data, base, cap, dch)
};
if nb != base {
flags = 0;
base = nb;
if base > stop_lim || base.wrapping_sub(field_start) > field_lim {
continue;
}
}
}
}
}
let mut start_sep: u64 = (flags >> 1) & 1;
let m = if stepped && use_cached_first {
use_cached_first = false;
let rel = start_at.wrapping_sub(base) & 63;
let shift = ALL.wrapping_shl(rel as u32);
start_sep = one.wrapping_shl(rel as u32);
BlockMasks { delim: blk.delim & shift, quote: blk.quote & shift, lf: blk.lf & shift, cr: blk.cr & shift }
} else {
let raw = block_masks_of(U8x64::load(data, base as usize), dch, qch);
if stepped {
blk = Block { base, delim: raw.delim, quote: raw.quote, lf: raw.lf, cr: raw.cr };
}
raw
};
let prev_cr = (flags >> 2) & 1;
let cr = m.cr;
let sep = m.delim | m.lf | cr;
// Pure unquoted block (LF, CRLF, bare-CR, cached first block, or non-strict quotes).
if matches!(carry, QuoteCarry::Closed) && plain_quotes(m.quote, sep, start_sep, strict) {
let no_cr = (cr | prev_cr) == 0;
let mut nl = if no_cr {
m.lf
} else {
newline_mask(m.lf, cr, prev_cr)
};
let crlf = if no_cr {
0
} else {
crlf_mask(data, base, m.lf, cr)
};
let cr_last = cr >> 63;
flags = ((sep >> 63) << 1) | (cr_last << 2) | (cr_last << 3);
let mut d_all = m.delim;
if !eof && nl != 0 && Pending::len(pending) != 0 {
flush_buf(pending, sink, data, o, unesc, scratch, &mut ubuf.overflow);
}
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let d = d_all & rt::u64_::mask_below(ebit);
d_all ^= d;
let stop = base.wrapping_add(ebit);
if (d | row_fields) != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(emit_delim_mask(sink, data, o, base, d | one.wrapping_shl(ebit as u32), &mut field_start));
}
let next = stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1));
if track_lines {
line = line.wrapping_add(if eof {
1
} else {
1u64.wrapping_add(extra)
});
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
if !eof {
row_start = next;
extra = 0;
}
field_start = next;
row_fields = 0;
}
if d_all != 0 {
if eof {
row_fields = row_fields.wrapping_add(emit_delim_mask(sink, data, o, base, d_all, &mut field_start));
} else {
row_fields = row_fields.wrapping_add(d_all.count_ones() as u64);
field_start = pending.plain_block(base, d_all, field_start);
}
}
base = base.wrapping_add(64);
continue;
}
// Linear 64-byte quoted/escaped block (shared across EOF and buffered streaming,
// kept inline in scan_core so `eof`, `track_lines`, and `batch_rows` fold away).
let step = quote_block_step(m, carry);
let q_open = step.q_open;
let real_cr = step.real_cr;
if quote_faults(q_open, step.real_sep, start_sep, step.after_q_close) != 0 {
hit_cold = true;
break;
}
let mut esc_rem = step.esc_mask;
let mut nl_m = newline_mask(step.real_lf, real_cr, prev_cr);
let crlf = crlf_mask(data, base, step.real_lf, real_cr);
let mut rem_nl_q: u64 = if track_lines && ((m.lf | cr) & step.in_q) != 0 {
newline_mask(m.lf, cr, (flags >> 3) & 1) & step.in_q
} else {
0
};
let mut d_all = step.real_delim;
let both = d_all | nl_m;
let nf_tail = ((step.real_sep >> 63) << 1) | ((real_cr >> 63) << 2) | ((cr >> 63) << 3);
if field_start < base && both == 0 {
let nf = (flags & (F_CQUOTED | F_CESC)) | (if esc_rem != 0 {
F_CESC
} else {
0
});
if track_lines && rem_nl_q != 0 {
if eof {
line = line.wrapping_add(rem_nl_q.count_ones() as u64);
} else {
extra = extra.wrapping_add(rem_nl_q.count_ones() as u64);
}
}
flags = nf | nf_tail;
carry = step.next;
base = base.wrapping_add(64);
continue;
}
if !eof && nl_m != 0 && Pending::len(pending) != 0 {
flush_buf(pending, sink, data, o, unesc, scratch, &mut ubuf.overflow);
}
if field_start < base {
let fbit = both.trailing_zeros() as u64 & 63;
let fstop = base.wrapping_add(fbit);
let cq = (flags >> 4) & 1;
row_fields = row_fields.wrapping_add(1);
let fmask = rt::u64_::mask_below(fbit);
let fesc = esc_rem & fmask;
if eof || nl_m != 0 {
if cq != 0 && ((flags & F_CESC) | fesc) != 0 {
if do_unesc {
emit_escaped_straddle(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), scratch, &mut ubuf.overflow);
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), Quoting::Escaped);
}
esc_rem ^= fesc;
} else {
let qk: Quoting = if cq != 0 {
Quoting::Quoted
} else {
Quoting::Plain
};
emit_clamped(sink, data, o, field_start.wrapping_add(cq), fstop.wrapping_sub(cq), qk);
}
if (nl_m.wrapping_shr(fbit as u32) & 1) != 0 {
nl_m = rt::u64_::clear_lowest(nl_m);
if track_lines && rem_nl_q != 0 {
let qn = take_quoted_newlines(&mut rem_nl_q, fmask);
if eof {
line = line.wrapping_add(qn);
} else {
extra = extra.wrapping_add(qn);
}
}
let next = fstop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(fbit as u32) & 1));
if track_lines {
line = line.wrapping_add(if eof {
1
} else {
1u64.wrapping_add(extra)
});
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
if !eof {
row_start = next;
extra = 0;
}
field_start = next;
row_fields = 0;
} else {
d_all = rt::u64_::clear_lowest(d_all);
field_start = fstop.wrapping_add(1);
}
} else {
d_all = rt::u64_::clear_lowest(d_all);
push_pending_span(pending, field_start, fstop, cq, (flags & F_CESC) | fesc);
esc_rem ^= fesc;
field_start = fstop.wrapping_add(1);
}
}
while nl_m != 0 {
let ebit = nl_m.trailing_zeros() as u64 & 63;
nl_m = rt::u64_::clear_lowest(nl_m);
let before = rt::u64_::mask_below(ebit);
let d = d_all & before;
d_all ^= d;
let stop = base.wrapping_add(ebit);
if (d | row_fields) != 0 || stop != field_start {
let row_m = d | one.wrapping_shl(ebit as u32);
row_fields = row_fields.wrapping_add(row_m.count_ones() as u64);
let row_esc = esc_rem & before;
if row_esc == 0 {
let _ = emit_quoted_run(sink, data, o, base, q_open, row_m, field_start);
} else {
let _ = emit_escaped_run(sink, data, o, base, q_open, row_esc, row_m, field_start, unesc, scratch);
esc_rem ^= row_esc;
}
}
if track_lines && rem_nl_q != 0 {
let qn = take_quoted_newlines(&mut rem_nl_q, before);
if eof {
line = line.wrapping_add(qn);
} else {
extra = extra.wrapping_add(qn);
}
}
let next = stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1));
if track_lines {
line = line.wrapping_add(if eof {
1
} else {
1u64.wrapping_add(extra)
});
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
if !eof {
row_start = next;
extra = 0;
}
field_start = next;
row_fields = 0;
}
if d_all != 0 {
row_fields = row_fields.wrapping_add(d_all.count_ones() as u64);
if eof {
field_start = if esc_rem == 0 {
emit_quoted_run(sink, data, o, base, q_open, d_all, field_start)
} else {
emit_escaped_run(sink, data, o, base, q_open, esc_rem, d_all, field_start, unesc, scratch)
};
} else {
let mut rem = esc_rem & (ALL << (field_start.wrapping_sub(base) & 63));
while d_all != 0 {
let sbit = d_all.trailing_zeros() as u64 & 63;
d_all = rt::u64_::clear_lowest(d_all);
let stop = base.wrapping_add(sbit);
let frel = field_start.wrapping_sub(base) & 63;
let esc = rem & rt::u64_::mask_below(sbit);
rem ^= esc;
push_pending_span(pending, field_start, stop, q_open.wrapping_shr(frel as u32) & 1, esc);
field_start = stop.wrapping_add(1);
}
}
}
if track_lines && rem_nl_q != 0 {
if eof {
line = line.wrapping_add(rem_nl_q.count_ones() as u64);
} else {
extra = extra.wrapping_add(rem_nl_q.count_ones() as u64);
}
}
flags = tail_carry_flags(nf_tail, field_start, base, q_open, esc_rem);
carry = step.next;
base = base.wrapping_add(64);
}
// Complete the in-progress row on a SIMD bailout or at the sub-64-byte tail.
// At EOF, `base <= n` holds, so rewind newlines already counted in `[field_start, base)`.
if !hit_cold && row_fields == 0 && field_start >= n {
break;
}
let cold_rs = if eof {
field_start
} else {
row_start
};
let cold_line = if eof && track_lines && field_start < base {
line.wrapping_sub(count_newlines(data, field_start, base))
} else {
line
};
match finish_cold_step(data, cold_rs, field_start, row_fields, cold_line, track_lines, plan, o, unesc, pending, sink, scratch, &mut ubuf.overflow)? {
Some(r) => {
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(r.fields);
if batch_full(batch_rows, rows, total_fields) {
plan.blk_valid = false;
return Ok(PrefixResult { consumed: r.next, rows, fields: total_fields, line: r.line });
}
row_start = r.next;
field_start = r.next;
row_fields = 0;
line = r.line;
extra = 0;
if !hit_cold || r.next > stop_lim {
break;
}
flags = F_SEP;
carry = QuoteCarry::Closed;
base = r.next;
},
None => return Ok(PrefixResult { consumed: row_start, rows, fields: total_fields, line }),
}
}
let at = if eof {
field_start
} else {
row_start
};
let tail = PrefixResult { consumed: at, rows, fields: total_fields, line };
if at >= n {
return Ok(tail);
}
drain_cold_rows(data, tail, batch_rows, lines, plan, o, unesc, pending, sink, scratch, &mut ubuf.overflow)
}
