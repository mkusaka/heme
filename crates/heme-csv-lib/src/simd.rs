//! `pkg/csv/simd.blood`.
use crate::*;

pub(crate) const ALL: u64 = 0xffff_ffff_ffff_ffff;

/// Inline 64-bit cumulative quote-parity XOR (`prefix_xor(q) ^ prev`) in pure GPR ALU.
/// Avoids an out-of-line `+pclmul` call + `vzeroupper` register clobber per 64-byte quoted block.
#[inline(always)]
pub(crate) fn prefix_xor_carry(q: u64, prev: u64) -> u64 {
let mut p = q ^ (q << 1);
p ^= p << 2;
p ^= p << 4;
p ^= p << 8;
p ^= p << 16;
(p ^ (p << 32)) ^ prev
}

/// Carry between 64-byte structural blocks: whether a quoted field is open entering the block,
/// whether the previous block ended on a closing quote (lane 63), or neither.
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

/// Result of one shared 64-byte structural quote-parity step.
#[derive(Clone, Copy, Debug)]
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

#[inline]
pub(crate) fn block_masks_of(v: U8x64, dch: u8, qch: u8) -> BlockMasks {
BlockMasks { delim: v.eq(U8x64::splat(dch)).bitmask(), quote: v.eq(U8x64::splat(qch)).bitmask(), lf: v.eq(U8x64::splat(b'\n')).bitmask(), cr: v.eq(U8x64::splat(b'\r')).bitmask() }
}

/// The one 64-byte structural quote-parity step: quote mask -> prefix-XOR with typed carry ->
/// open/close masks, escape-doubling mask, and outside-quote delimiter/newline masks.
#[inline(always)]
pub(crate) fn quote_block_step(m: BlockMasks, carry: QuoteCarry) -> QuoteBlock {
let prev_in_q: u64 = if matches!(carry, QuoteCarry::Inside) {
ALL
} else {
0
};
let in_q = prefix_xor_carry(m.quote, prev_in_q);
let q_open = m.quote & in_q;
let q_close = m.quote & !in_q;
let unquoted = !in_q;
let real_delim = m.delim & unquoted;
let real_lf = m.lf & unquoted;
let real_cr = m.cr & unquoted;
let prior_close: u64 = if matches!(carry, QuoteCarry::AfterClose) {
1
} else {
0
};
let after_q_close = (q_close << 1) | prior_close;
let next = if (in_q >> 63) != 0 {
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

/// Precompute 64-bit CRLF mask once per block so row loops compute `next = stop + 1 + ((crlf >> ebit) & 1)`
/// branchlessly without keeping `real_lf` and `real_cr` live across rows.
#[inline(always)]
pub(crate) fn crlf_mask(data: &[u8], base: u64, real_lf: u64, real_cr: u64) -> u64 {
if real_cr == 0 {
return 0;
}
let mut m = real_cr & (real_lf >> 1);
if (real_cr >> 63) != 0 && base.wrapping_add(64) < data.len() as u64 && data[base.wrapping_add(64) as usize] == b'\n' {
m = m | (1u64 << 63);
}
m
}

/// Generic-inlined `u8x64` (`vptest`) skip over interior 64-byte blocks of an unquoted field (`0` `callq`s).
#[inline]
pub(crate) fn skip_plain_64(data: &[u8], start_base: u64, field_start: u64, lim64: u64, field_lim: u64, dch: u8, qch: u8, strict: bool) -> u64 {
let cap_end = if lim64 > field_start && lim64.wrapping_sub(field_start) > field_lim {
field_start.wrapping_add(field_lim)
} else {
lim64
};
let mut base = start_base;
if !strict {
while base <= cap_end && base.wrapping_add(64) <= data.len() as u64 {
let v = U8x64::load(data, base as usize);
if (v.eq(U8x64::splat(dch)) | v.eq(U8x64::splat(b'\n')) | v.eq(U8x64::splat(b'\r'))).any() {
return base;
}
base = base.wrapping_add(64);
}
return base;
}
while base <= cap_end && base.wrapping_add(64) <= data.len() as u64 {
let v = U8x64::load(data, base as usize);
if (v.eq(U8x64::splat(dch)) | v.eq(U8x64::splat(b'\n')) | v.eq(U8x64::splat(b'\r')) | v.eq(U8x64::splat(qch))).any() {
return base;
}
base = base.wrapping_add(64);
}
base
}

/// Generic-inlined `u8x64` (`vptest`) skip over interior 64-byte blocks of a quoted field (`0` `callq`s).
#[inline]
pub(crate) fn skip_quoted_64(data: &[u8], start_base: u64, field_start: u64, lim64: u64, field_lim: u64, qch: u8, prev_all_cr_in: u64, track_lines: bool) -> (u64, u64, u64) {
let cap_end = if lim64 > field_start && lim64.wrapping_sub(field_start) > field_lim {
field_start.wrapping_add(field_lim)
} else {
lim64
};
let mut base = start_base;
if !track_lines {
while base <= cap_end && base.wrapping_add(64) <= data.len() as u64 {
let v = U8x64::load(data, base as usize);
if v.eq(U8x64::splat(qch)).any() {
return (base, 0, 0);
}
base = base.wrapping_add(64);
}
return (base, 0, 0);
}
let mut lines: u64 = 0;
let mut prev_all_cr = prev_all_cr_in;
while base <= cap_end && base.wrapping_add(64) <= data.len() as u64 {
let v = U8x64::load(data, base as usize);
if v.eq(U8x64::splat(qch)).any() {
return (base, lines, prev_all_cr);
}
if (v.eq(U8x64::splat(b'\n')) | v.eq(U8x64::splat(b'\r'))).any() {
let lf = v.eq(U8x64::splat(b'\n')).bitmask();
let cr = v.eq(U8x64::splat(b'\r')).bitmask();
lines = lines.wrapping_add((cr | (lf & !((cr << 1) | prev_all_cr))).count_ones() as u64);
prev_all_cr = cr >> 63;
} else {
prev_all_cr = 0;
}
base = base.wrapping_add(64);
}
(base, lines, prev_all_cr)
}

// Packed per-block flags in `flags: u64` for linear 64-byte streaming (saves GPRs in hot loops):
//   bit 1: prev_sep      bit 2: prev_cr      bit 3: prev_all_cr
//   bit 4: carry_quoted  bit 5: carry_esc
pub(crate) const F_SEP: u64 = 2;

pub(crate) const F_PCR: u64 = 4;

pub(crate) const F_ACR: u64 = 8;

pub(crate) const F_CQUOTED: u64 = 16;

pub(crate) const F_CESC: u64 = 32;

/// Translate a cold-row failure once: stream-relative offsets always shift by `base_offset`,
/// and lazy scans add the line at `row_start` from their fixed origin only on this error path.
#[cold]
pub(crate) fn cold_step_error(data: &[u8], row_start: u64, track_lines: bool, base_offset: u64, origin: LineOrigin, e: Error) -> Error {
let shifted = Error::shifted(e, base_offset);
if track_lines {
shifted
} else {
shift_err_line(shifted, line_at(data, origin.at, origin.line, row_start))
}
}

/// Complete one cold/tail row starting at `field_start`. At EOF,
/// emits directly to `sink`; for `StreamState` (`eof = false`), buffers in `pending` and flushes only if complete.
#[cold]
pub(crate) fn finish_cold_step<S: FieldSink, P: Pending + FieldSink>(data: &[u8], row_start: u64, field_start: u64, row_fields: u64, line: u64, track_lines: bool, plan: ScanPlan, o: Options, pending: &mut P, sink: &mut S, scratch: &mut [u8], overflow: &mut Bytes) -> Result<Option<Row>, Error> {
let ex = if field_start > row_start {
count_newlines(data, row_start, field_start)
} else {
0
};
let cold_line = if track_lines {
line
} else {
0
};
let base_offset = plan.base_offset;
let origin = plan.origin;
if !pending.buffered() {
let r_raw: Row = finish_one_cold_row(data, field_start, row_fields, cold_line + ex, o, sink, scratch, overflow).map_err(|e| cold_step_error(data, row_start, track_lines, base_offset, origin, e))?;
let r = if track_lines {
r_raw
} else {
Row { next: r_raw.next, fields: r_raw.fields, line: 0 }
};
FieldSink::on_row(sink, r);
return Ok(Some(r));
}
let r: Row = match finish_one_cold_row(data, field_start, row_fields, line + ex, o, pending, scratch, overflow) { Ok(v) => v, Err(Error::UnclosedQuote { .. }) => {
Pending::clear(pending);
return Ok(None);
}, Err(e) => {
Pending::clear(pending);
return Err(cold_step_error(data, row_start, track_lines, base_offset, origin, e));
}, };
if !row_is_complete(data, r.next, o, false) {
Pending::clear(pending);
return Ok(None);
}
flush_buf(pending, sink, data, o, scratch, overflow);
FieldSink::on_row(sink, r);
Ok(Some(r))
}

/// An opening quote must follow a separator or close (the second
/// half of an escape). A close must precede a separator or another
/// quote. A violation hands the record to the exact grammar, which
/// decides whether this dialect permits the offending byte.
#[inline(always)]
pub(crate) fn quote_faults(opens: u64, separators: u64, start_sep: u64, after_close: u64) -> u64 {
let after_sep = (separators << 1) | start_sep;
(opens & !(after_sep | after_close)) | (after_close & !(separators | opens))
}

#[inline(always)]
pub(crate) fn plain_quotes(q: u64, separators: u64, start_sep: u64, strict: bool) -> bool {
q == 0 || (!strict && (q & ((separators << 1) | start_sep)) == 0)
}

/// The one linear 64-byte SIMD CSV scanner behind [[scan_all]], [[fold_all]], batched
/// [[for_each_row]]/[[scan_rows]]/[[fold_rows]], single-row [[Cursor.scan_row]], and chunked
/// [[StreamReader]]. Its shape and line policy arrive as types, so each caller monomorphizes to
/// its own loop with no dynamic dispatch and no mode test inside the 64-byte block.
pub(crate) fn scan_core<S: FieldSink, L: LinePolicy, B: BatchSpan, P: Pending + FieldSink>(data: &[u8], sink: &mut S, plan: &mut ScanPlan, o: Options, ubuf: &mut UnescBuf, lines: &L, batch: &B, pending: &mut P) -> Result<PrefixResult, Error> {
let eof = !pending.buffered();
let batch_rows = batch.rows();
let stepped = batch_rows != 0;
let track_lines = LinePolicy::enabled(lines);
let start_at = plan.start_at;
let start_line = plan.start_line;
let do_unesc = sink.unescape();
if !eof {
Pending::clear(pending);
}
if start_at >= data.len() as u64 {
return Ok(PrefixResult { consumed: start_at, rows: 0, fields: 0, line: if track_lines {
start_line
} else {
0
} });
}
if do_unesc && (ubuf.scratch.len() as u64) < SCRATCH_INIT {
grow_scratch(&mut ubuf.scratch, SCRATCH_INIT);
}
let scratch = if do_unesc && ubuf.scratch.len() as u64 >= SCRATCH_INIT {
&mut ubuf.scratch[..SCRATCH_INIT as usize]
} else {
&mut ubuf.scratch[..0]
};
let dch = o.delimiter;
let qch = o.quote;
let strict = o.strict_quotes;
let max_field = o.max_field_bytes;
let max_fields = o.max_fields_per_row;
if is_bad_opts(data.len() as u64, o) || (!eof && data.len() < 65) || (stepped && start_at > (data.len() as u64).wrapping_sub(64)) {
let mut at = start_at;
let mut line: u64 = if track_lines {
start_line
} else {
0
};
let mut rows: u64 = 0;
let mut total_fields: u64 = 0;
while at < data.len() as u64 {
match finish_cold_step(data, at, at, 0, line, track_lines, *plan, o, pending, sink, scratch, &mut ubuf.overflow)? {
Some(r) => {
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(r.fields);
if batch_full(batch_rows, rows, total_fields) {
plan.blk_valid = false;
return Ok(PrefixResult { consumed: r.next, rows, fields: total_fields, line: r.line });
}
at = r.next;
line = r.line;
},
None => break,
}
}
return Ok(PrefixResult { consumed: at, rows, fields: total_fields, line });
}
let lim64 = (data.len() as u64).wrapping_sub(64);
let stop_lim: u64 = if eof {
lim64
} else {
(data.len() as u64).wrapping_sub(65)
};
let field_lim = max_field.wrapping_sub(64);
let cols_lim = max_fields.wrapping_sub(65);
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
let mut line: u64 = if track_lines {
start_line
} else {
0
};
let mut extra: u64 = 0;
let mut rows: u64 = 0;
let mut total_fields: u64 = 0;
let mut flags: u64 = F_SEP;
let mut carry: QuoteCarry = QuoteCarry::Closed;
while base <= stop_lim {
let mut hit_cold = false;
while base <= stop_lim {
if (base > field_start && base.wrapping_sub(field_start) > field_lim) || row_fields > cols_lim {
hit_cold = true;
break;
}
if field_start.wrapping_add(64) <= base {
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
let nb = skip_plain_64(data, base, field_start, stop_lim, field_lim, dch, qch, strict);
if nb != base {
flags = 0;
base = nb;
if base > stop_lim || base.wrapping_sub(field_start) > field_lim {
continue;
}
}
}
}
let mut delim: u64 = 0;
let mut q: u64 = 0;
let mut lf: u64 = 0;
let mut cr: u64 = 0;
let mut start_sep: u64 = (flags >> 1) & 1;
if stepped && use_cached_first {
use_cached_first = false;
let rel = start_at.wrapping_sub(base);
let shift = ALL << (rel & 63);
delim = blk.delim & shift;
q = blk.quote & shift;
lf = blk.lf & shift;
cr = blk.cr & shift;
start_sep = 1u64 << (rel & 63);
} else {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let v = U8x64::load(w, 0);
let qv = v.eq(U8x64::splat(qch));
let crv = v.eq(U8x64::splat(b'\r'));
if eof && matches!(carry, QuoteCarry::Closed) && (flags & F_PCR) == 0 && !(qv | crv).any() {
let d_fast = v.eq(U8x64::splat(dch)).bitmask();
let lf_fast = v.eq(U8x64::splat(b'\n')).bitmask();
if stepped {
blk = Block { base, delim: d_fast, quote: 0, lf: lf_fast, cr: 0 };
}
let mut d_all = d_fast;
let mut nl = lf_fast;
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let mut d = d_all & before;
d_all = d_all & !before;
row_fields = row_fields.wrapping_add(d.count_ones() as u64);
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
field_start = stop.wrapping_add(1);
}
let stop = base.wrapping_add(ebit);
if row_fields != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(1);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
}
let next = stop.wrapping_add(1);
if track_lines {
line = line.wrapping_add(1);
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
field_start = next;
row_fields = 0;
}
if d_all != 0 {
row_fields = row_fields.wrapping_add(d_all.count_ones() as u64);
while d_all != 0 {
let stop = base.wrapping_add((d_all.trailing_zeros() as u64 & 63));
d_all = rt::u64_::clear_lowest(d_all);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
field_start = stop.wrapping_add(1);
}
}
flags = ((d_fast | lf_fast) >> 63) << 1;
base = base.wrapping_add(64);
continue;
}
delim = v.eq(U8x64::splat(dch)).bitmask();
q = qv.bitmask();
lf = v.eq(U8x64::splat(b'\n')).bitmask();
cr = crv.bitmask();
if stepped {
blk = Block { base, delim, quote: q, lf, cr };
}
}
let prev_cr = (flags >> 2) & 1;
// Pure unquoted block (CRLF, bare-CR, cached first block, or non-strict mid-field bare quotes).
if matches!(carry, QuoteCarry::Closed) && plain_quotes(q, delim | lf | cr, start_sep, strict) {
let rec_end = cr | (lf & !((cr << 1) | prev_cr));
let crlf = crlf_mask(data, base, lf, cr);
let mut d_all = delim;
let mut nl = rec_end;
if !eof && nl != 0 && Pending::len(pending) != 0 {
flush_buf(pending, sink, data, o, scratch, &mut ubuf.overflow);
}
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let mut d = d_all & before;
d_all = d_all & !before;
row_fields = row_fields.wrapping_add(d.count_ones() as u64);
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
field_start = stop.wrapping_add(1);
}
let stop = base.wrapping_add(ebit);
if row_fields != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(1);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
}
let next = stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1));
let next_line: u64 = if track_lines {
if eof {
line.wrapping_add(1)
} else {
line.wrapping_add(1).wrapping_add(extra)
}
} else {
0
};
FieldSink::on_row(sink, Row { next, fields: row_fields, line: next_line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line: next_line });
}
if !eof {
row_start = next;
extra = 0;
}
field_start = next;
row_fields = 0;
line = next_line;
}
let d_cnt = d_all.count_ones() as u64;
row_fields = row_fields.wrapping_add(d_cnt);
if eof {
while d_all != 0 {
let stop = base.wrapping_add((d_all.trailing_zeros() as u64 & 63));
d_all = rt::u64_::clear_lowest(d_all);
emit_clamped(sink, data, o, field_start, stop, Quoting::Plain);
field_start = stop.wrapping_add(1);
}
} else {
field_start = pending.plain_block(base, d_all, field_start);
}
let c63 = cr >> 63;
flags = (((delim | lf | cr) >> 63) << 1) | (c63 << 2) | (c63 << 3);
base = base.wrapping_add(64);
continue;
}
// Linear 64-byte quoted/escaped streaming via the shared quote-parity step.
let step = quote_block_step(BlockMasks { delim, quote: q, lf, cr }, carry);
let q_open = step.q_open;
let real_d = step.real_delim;
let real_lf = step.real_lf;
let real_cr = step.real_cr;
let real_sep = step.real_sep;
if quote_faults(q_open, real_sep, start_sep, step.after_q_close) != 0 {
hit_cold = true;
break;
}
let esc_mask = step.esc_mask;
let nl = real_cr | (real_lf & !((real_cr << 1) | prev_cr));
let crlf = crlf_mask(data, base, real_lf, real_cr);
let mut rem_nl_q: u64 = if track_lines && ((lf | cr) & step.in_q) != 0 {
(cr | (lf & !((cr << 1) | ((flags >> 3) & 1)))) & step.in_q
} else {
0
};
let both = real_d | nl;
let nf_tail = ((real_sep >> 63) << 1) | ((real_cr >> 63) << 2) | ((cr >> 63) << 3);
if field_start < base && both == 0 {
let nf = (flags & (F_CQUOTED | F_CESC)) | (if esc_mask != 0 {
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
// Keep both EOF quoted branches inline in scan_core: extracting a shared generic helper
// exceeds the cross-shard @inline(always) op cap (256 ops), forcing an out-of-line call
// per 64-byte block and losing const-prop of allow_esc/track_lines/do_unesc/batch_rows.
// Fast branchless no-escape quoted path.
if eof && esc_mask == 0 && (flags & F_CESC) == 0 {
let mut d_all = real_d;
let mut nl_m = nl;
if field_start < base {
let fbit = both.trailing_zeros() as u64 & 63;
let fstop = base.wrapping_add(fbit);
let cq = (flags >> 4) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(cq), fstop.wrapping_sub(cq), if cq != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
row_fields = row_fields.wrapping_add(1);
if (nl_m.wrapping_shr(fbit as u32) & 1) != 0 {
nl_m = rt::u64_::clear_lowest(nl_m);
if track_lines && rem_nl_q != 0 {
let fmask = 1u64.wrapping_shl(fbit as u32).wrapping_sub(1);
line = line.wrapping_add((rem_nl_q & fmask).count_ones() as u64);
rem_nl_q = rem_nl_q & !fmask;
}
let next = fstop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(fbit as u32) & 1));
if track_lines {
line = line.wrapping_add(1);
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
field_start = next;
row_fields = 0;
} else {
d_all = rt::u64_::clear_lowest(d_all);
field_start = fstop.wrapping_add(1);
}
}
while nl_m != 0 {
let ebit = nl_m.trailing_zeros() as u64 & 63;
nl_m = rt::u64_::clear_lowest(nl_m);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let mut d = d_all & before;
d_all = d_all & !before;
row_fields = row_fields.wrapping_add(d.count_ones() as u64);
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
field_start = stop.wrapping_add(1);
}
let stop = base.wrapping_add(ebit);
if row_fields != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(1);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
if track_lines && rem_nl_q != 0 {
line = line.wrapping_add((rem_nl_q & before).count_ones() as u64);
rem_nl_q = rem_nl_q & !before;
}
let next = stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1));
if track_lines {
line = line.wrapping_add(1);
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
field_start = next;
row_fields = 0;
}
if d_all != 0 {
row_fields = row_fields.wrapping_add(d_all.count_ones() as u64);
while d_all != 0 {
let stop = base.wrapping_add((d_all.trailing_zeros() as u64 & 63));
d_all = rt::u64_::clear_lowest(d_all);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
field_start = stop.wrapping_add(1);
}
}
if track_lines && rem_nl_q != 0 {
line = line.wrapping_add(rem_nl_q.count_ones() as u64);
}
let mut nf = nf_tail;
if field_start < base.wrapping_add(64) {
if ((q_open >> (field_start.wrapping_sub(base) & 63)) & 1) != 0 {
nf = nf | F_CQUOTED;
}
}
flags = nf;
carry = step.next;
base = base.wrapping_add(64);
continue;
}
if eof {
let mut d_all = real_d;
let mut nl_m = nl;
let mut esc_rem = esc_mask;
if field_start < base {
let fbit = both.trailing_zeros() as u64 & 63;
let fstop = base.wrapping_add(fbit);
if (flags & F_CQUOTED) == 0 {
emit_clamped(sink, data, o, field_start, fstop, Quoting::Plain);
} else {
let fmask = 1u64.wrapping_shl(fbit as u32).wrapping_sub(1);
let is_esc = (flags & F_CESC) != 0 || (esc_rem & fmask) != 0;
esc_rem = esc_rem & !fmask;
if !is_esc || !do_unesc {
emit_clamped(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), if is_esc {
Quoting::Escaped
} else {
Quoting::Quoted
});
} else {
emit_escaped_straddle(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), scratch, &mut ubuf.overflow);
}
}
row_fields = row_fields.wrapping_add(1);
if (nl_m.wrapping_shr(fbit as u32) & 1) != 0 {
nl_m = rt::u64_::clear_lowest(nl_m);
if track_lines && rem_nl_q != 0 {
let fmask = 1u64.wrapping_shl(fbit as u32).wrapping_sub(1);
line = line.wrapping_add((rem_nl_q & fmask).count_ones() as u64);
rem_nl_q = rem_nl_q & !fmask;
}
let next = fstop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(fbit as u32) & 1));
if track_lines {
line = line.wrapping_add(1);
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
field_start = next;
row_fields = 0;
} else {
d_all = rt::u64_::clear_lowest(d_all);
field_start = fstop.wrapping_add(1);
}
}
while nl_m != 0 {
let ebit = nl_m.trailing_zeros() as u64 & 63;
nl_m = rt::u64_::clear_lowest(nl_m);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let mut d = d_all & before;
d_all = d_all & !before;
if (esc_rem & before) == 0 {
row_fields = row_fields.wrapping_add(d.count_ones() as u64);
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
field_start = stop.wrapping_add(1);
}
let stop = base.wrapping_add(ebit);
if row_fields != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(1);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
} else {
let mut row_m = d | 1u64.wrapping_shl(ebit as u32);
while row_m != 0 {
let sbit = row_m.trailing_zeros() as u64 & 63;
row_m = rt::u64_::clear_lowest(row_m);
let stop = base.wrapping_add(sbit);
if sbit != ebit || row_fields != 0 || stop != field_start {
row_fields = row_fields.wrapping_add(1);
let frel = field_start.wrapping_sub(base) & 63;
let fmask = 1u64.wrapping_shl(sbit as u32).wrapping_sub(1) ^ 1u64.wrapping_shl(frel as u32).wrapping_sub(1);
let ebits = esc_rem & fmask;
if ebits != 0 {
if do_unesc {
let crel = frel.wrapping_add(1) & 63;
emit_escaped_drop64(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), ebits.wrapping_shr(crel as u32), scratch);
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), Quoting::Escaped);
}
} else {
let qbit = q_open.wrapping_shr(frel as u32) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
}
field_start = stop.wrapping_add(1);
}
esc_rem = esc_rem & !before;
}
if track_lines && rem_nl_q != 0 {
line = line.wrapping_add((rem_nl_q & before).count_ones() as u64);
rem_nl_q = rem_nl_q & !before;
}
let stop_nl = base.wrapping_add(ebit);
let next = stop_nl.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1));
if track_lines {
line = line.wrapping_add(1);
}
FieldSink::on_row(sink, Row { next, fields: row_fields, line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
if batch_full(batch_rows, rows, total_fields) {
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total_fields, line });
}
field_start = next;
row_fields = 0;
}
if d_all != 0 {
row_fields = row_fields.wrapping_add(d_all.count_ones() as u64);
if esc_rem == 0 {
while d_all != 0 {
let stop = base.wrapping_add((d_all.trailing_zeros() as u64 & 63));
d_all = rt::u64_::clear_lowest(d_all);
let qbit = (q_open >> (field_start.wrapping_sub(base) & 63)) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
field_start = stop.wrapping_add(1);
}
} else {
while d_all != 0 {
let sbit = d_all.trailing_zeros() as u64 & 63;
d_all = rt::u64_::clear_lowest(d_all);
let stop = base.wrapping_add(sbit);
let frel = field_start.wrapping_sub(base) & 63;
let fmask = 1u64.wrapping_shl(sbit as u32).wrapping_sub(1) ^ 1u64.wrapping_shl(frel as u32).wrapping_sub(1);
let ebits = esc_rem & fmask;
if ebits != 0 {
if do_unesc {
let crel = frel.wrapping_add(1) & 63;
emit_escaped_drop64(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), ebits.wrapping_shr(crel as u32), scratch);
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), Quoting::Escaped);
}
} else {
let qbit = q_open.wrapping_shr(frel as u32) & 1;
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
field_start = stop.wrapping_add(1);
}
}
}
if track_lines && rem_nl_q != 0 {
line = line.wrapping_add(rem_nl_q.count_ones() as u64);
}
let mut nf = nf_tail;
if field_start < base.wrapping_add(64) {
let srel = field_start.wrapping_sub(base) & 63;
let tail_mask = ALL.wrapping_shl(srel as u32);
if (q_open.wrapping_shr(srel as u32) & 1) != 0 {
nf = nf | F_CQUOTED;
}
if (esc_mask & tail_mask) != 0 {
nf = nf | F_CESC;
}
}
flags = nf;
carry = step.next;
base = base.wrapping_add(64);
continue;
}
// Buffered streaming (`eof = false`) quoted path: flush only on complete row boundary.
let has_nl = nl != 0;
if has_nl && Pending::len(pending) != 0 {
flush_buf(pending, sink, data, o, scratch, &mut ubuf.overflow);
}
let up_to_nl: u64 = if has_nl {
ALL >> (nl.leading_zeros() as u64 & 63)
} else {
0
};
let mut emit_m = both & up_to_nl;
let mut defer_m: u64 = both & !up_to_nl;
if field_start < base {
let fbit = both.trailing_zeros() as u64 & 63;
let fstop = base.wrapping_add(fbit);
if has_nl {
emit_m = rt::u64_::clear_lowest(emit_m);
let cq = (flags >> 4) & 1;
let fmask = 1u64.wrapping_shl(fbit as u32).wrapping_sub(1);
if cq != 0 && ((flags & F_CESC) != 0 || (esc_mask & fmask) != 0) {
if do_unesc {
emit_escaped_straddle(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), scratch, &mut ubuf.overflow);
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(1), fstop.wrapping_sub(1), Quoting::Escaped);
}
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(cq), fstop.wrapping_sub(cq), if cq != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
row_fields = row_fields.wrapping_add(1);
if (nl.wrapping_shr(fbit as u32) & 1) != 0 {
if track_lines && rem_nl_q != 0 {
extra = extra.wrapping_add((rem_nl_q & fmask).count_ones() as u64);
rem_nl_q = rem_nl_q & !fmask;
}
let next = fstop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(fbit as u32) & 1));
let next_line: u64 = if track_lines {
line.wrapping_add(1).wrapping_add(extra)
} else {
0
};
FieldSink::on_row(sink, Row { next, fields: row_fields, line: next_line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
row_start = next;
field_start = next;
row_fields = 0;
line = next_line;
extra = 0;
} else {
field_start = fstop.wrapping_add(1);
}
} else {
defer_m = rt::u64_::clear_lowest(defer_m);
if (flags & F_CQUOTED) == 0 {
pending.push(FieldSpan { start: field_start, end: fstop, quoting: Quoting::Plain });
} else {
let fmask = 1u64.wrapping_shl(fbit as u32).wrapping_sub(1);
let is_esc = (flags & F_CESC) != 0 || (esc_mask & fmask) != 0;
pending.push(FieldSpan { start: field_start.wrapping_add(1), end: fstop.wrapping_sub(1), quoting: if is_esc {
Quoting::Escaped
} else {
Quoting::Quoted
} });
}
row_fields = row_fields.wrapping_add(1);
field_start = fstop.wrapping_add(1);
}
}
while emit_m != 0 {
let sbit = emit_m.trailing_zeros() as u64 & 63;
emit_m = rt::u64_::clear_lowest(emit_m);
let stop = base.wrapping_add(sbit);
let is_nl = (nl.wrapping_shr(sbit as u32) & 1) != 0;
if !is_nl || row_fields != 0 || stop != field_start {
let frel = field_start.wrapping_sub(base) & 63;
let qbit = q_open.wrapping_shr(frel as u32) & 1;
let fmask = 1u64.wrapping_shl(sbit as u32).wrapping_sub(1) ^ 1u64.wrapping_shl(frel as u32).wrapping_sub(1);
let ebits = if qbit != 0 {
esc_mask & fmask
} else {
0
};
if ebits != 0 {
if do_unesc {
let crel = frel.wrapping_add(1) & 63;
emit_escaped_drop64(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), ebits.wrapping_shr(crel as u32), scratch);
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(1), stop.wrapping_sub(1), Quoting::Escaped);
}
} else {
emit_clamped(sink, data, o, field_start.wrapping_add(qbit), stop.wrapping_sub(qbit), if qbit != 0 {
Quoting::Quoted
} else {
Quoting::Plain
});
}
row_fields = row_fields.wrapping_add(1);
}
if is_nl {
if track_lines && rem_nl_q != 0 {
let before = 1u64.wrapping_shl(sbit as u32).wrapping_sub(1);
extra = extra.wrapping_add((rem_nl_q & before).count_ones() as u64);
rem_nl_q = rem_nl_q & !before;
}
let next = stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(sbit as u32) & 1));
let next_line: u64 = if track_lines {
line.wrapping_add(1).wrapping_add(extra)
} else {
0
};
FieldSink::on_row(sink, Row { next, fields: row_fields, line: next_line });
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(row_fields);
row_start = next;
field_start = next;
row_fields = 0;
line = next_line;
extra = 0;
} else {
field_start = stop.wrapping_add(1);
}
}
while defer_m != 0 {
let sbit = defer_m.trailing_zeros() as u64 & 63;
defer_m = rt::u64_::clear_lowest(defer_m);
let stop = base.wrapping_add(sbit);
let frel = field_start.wrapping_sub(base) & 63;
if (q_open.wrapping_shr(frel as u32) & 1) == 0 {
pending.push(FieldSpan { start: field_start, end: stop, quoting: Quoting::Plain });
} else {
let fmask = 1u64.wrapping_shl(sbit as u32).wrapping_sub(1) ^ 1u64.wrapping_shl(frel as u32).wrapping_sub(1);
let qk = if (esc_mask & fmask) != 0 {
Quoting::Escaped
} else {
Quoting::Quoted
};
pending.push(FieldSpan { start: field_start.wrapping_add(1), end: stop.wrapping_sub(1), quoting: qk });
}
row_fields = row_fields.wrapping_add(1);
field_start = stop.wrapping_add(1);
}
if track_lines && rem_nl_q != 0 {
extra = extra.wrapping_add(rem_nl_q.count_ones() as u64);
}
let mut nf = nf_tail;
if field_start < base.wrapping_add(64) {
let srel = field_start.wrapping_sub(base) & 63;
let tail_mask = ALL.wrapping_shl(srel as u32);
if (q_open.wrapping_shr(srel as u32) & 1) != 0 {
nf = nf | F_CQUOTED;
}
if (esc_mask & tail_mask) != 0 {
nf = nf | F_CESC;
}
}
flags = nf;
carry = step.next;
base = base.wrapping_add(64);
}
if !hit_cold {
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
match finish_cold_step(data, cold_rs, field_start, row_fields, cold_line, track_lines, *plan, o, pending, sink, scratch, &mut ubuf.overflow)? {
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
flags = F_SEP;
carry = QuoteCarry::Closed;
base = r.next;
},
None => return Ok(PrefixResult { consumed: row_start, rows, fields: total_fields, line }),
}
}
let mut at = if eof {
field_start
} else {
row_start
};
if row_fields > 0 || field_start < data.len() as u64 {
let tail_rs = if eof {
field_start
} else {
row_start
};
let tail_line = if eof && track_lines && field_start < base {
let b_clamped = if base <= data.len() as u64 {
base
} else {
data.len() as u64
};
line.wrapping_sub(count_newlines(data, field_start, b_clamped))
} else {
line
};
match finish_cold_step(data, tail_rs, field_start, row_fields, tail_line, track_lines, *plan, o, pending, sink, scratch, &mut ubuf.overflow)? {
Some(r) => {
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(r.fields);
if batch_full(batch_rows, rows, total_fields) {
plan.blk_valid = false;
return Ok(PrefixResult { consumed: r.next, rows, fields: total_fields, line: r.line });
}
at = r.next;
line = r.line;
},
None => return Ok(PrefixResult { consumed: row_start, rows, fields: total_fields, line }),
}
}
while at < data.len() as u64 {
match finish_cold_step(data, at, at, 0, line, track_lines, *plan, o, pending, sink, scratch, &mut ubuf.overflow)? {
Some(r) => {
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(r.fields);
at = r.next;
line = r.line;
if batch_full(batch_rows, rows, total_fields) {
plan.blk_valid = false;
return Ok(PrefixResult { consumed: at, rows, fields: total_fields, line });
}
},
None => break,
}
}
Ok(PrefixResult { consumed: at, rows, fields: total_fields, line })
}
