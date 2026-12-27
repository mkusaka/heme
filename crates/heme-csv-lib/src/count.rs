//! `pkg/csv/count.blood`.
use crate::*;

/// Counting and indexing inspect the same masks. Only an index needs to
/// visit individual row starts, and only in a block containing a checkpoint.
pub trait Checkpoints {
fn enabled(&self) -> bool;
fn append(&mut self, offset: u64);
}

impl Checkpoints for NoopSink {
#[inline]
fn enabled(&self) -> bool {
false
}
#[inline]
fn append(&mut self, _offset: u64) {
}
}

impl Checkpoints for Vec<u64> {
#[inline]
fn enabled(&self) -> bool {
true
}
#[inline]
fn append(&mut self, offset: u64) {
self.push(offset);
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CheckpointCursor {
pub(crate) next: u64,
pub(crate) stride: u64,
pub(crate) base: u64,
}

#[inline]
pub(crate) fn record_checkpoint<I: Checkpoints>(cursor: &mut CheckpointCursor, out: &mut I, row: u64, start: u64) {
if Checkpoints::enabled(out) && row == cursor.next {
out.append(cursor.base.wrapping_add(start));
cursor.next = cursor.next.wrapping_add(cursor.stride);
}
}

#[inline]
pub(crate) fn block_checkpoints<I: Checkpoints>(cursor: &mut CheckpointCursor, out: &mut I, data: &[u8], base: u64, lf: u64, cr: u64, ends: u64, rows: u64, start: u64) {
if !Checkpoints::enabled(out) || cursor.next >= rows.wrapping_add(ends.count_ones() as u64) {
return;
}
let mut nl = ends;
let mut at = start;
let mut row = rows;
while nl != 0 {
record_checkpoint(cursor, out, row, at);
let bit = nl.trailing_zeros() as u64 & 63;
at = next_after_nl_masks(data, lf, cr, bit, base.wrapping_add(bit));
row = row.wrapping_add(1);
nl = rt::u64_::clear_lowest(nl);
}
}

pub(crate) fn count_tail_exact<I: Checkpoints>(data: &[u8], from: u64, from_line: u64, o: Options, rows_in: u64, eof: bool, cursor: &mut CheckpointCursor, out: &mut I) -> Result<CountResult, Error> {
let mut cur = Cursor::new(from, from_line);
let mut skip = NoopSink {  };
let mut rows = rows_in;
while cur.at < data.len() as u64 {
let at = cur.at;
let line = cur.line;
let step = match cur.scan_row(data, exact_line_opts(o), &mut skip) { Ok(v) => v, Err(Error::UnclosedQuote { line: opening, offset }) => {
if eof {
return Err(Error::UnclosedQuote { line: opening, offset });
}
break;
}, Err(e) => return Err(e), };
if matches!(step, None) {
break;
}
if !row_is_complete(data, cur.at, o, eof) {
return Ok(CountResult { consumed: at, rows, line });
}
record_checkpoint(cursor, out, rows, at);
rows += 1;
}
Ok(CountResult { consumed: cur.at, rows, line: cur.line })
}

/// Branchless 64-byte RFC 4180 quoted/mixed record counter using raw `u64` carries and deferred
/// `row_start` extraction per cap-safe burst.
pub(crate) fn count_quoted_burst<L: LinePolicy, C: CrMode, I: Checkpoints>(data: &[u8], start_at: u64, start_line: u64, stop_in: u64, dch: u8, qch: u8, limit: u64, max_rows: u64, lines: &L, crm: &C, cap_mode: &I) -> (u64, u64, u64) {
if data.len() < 64 {
return (start_at, 0, start_line);
}
let track = LinePolicy::enabled(lines);
let allow_cr = crm.allow();
let capped = Checkpoints::enabled(cap_mode);
let lim64 = (data.len() as u64).wrapping_sub(64);
let stop_lim = if stop_in < lim64 {
stop_in
} else {
lim64
};
let mut base = start_at;
let mut row_start = start_at;
let mut rows: u64 = 0;
let mut row_line = start_line;
let mut lines_total = start_line;
let mut prev_in_q: u64 = 0;
let mut prev_sep: u64 = 1;
let mut prev_close: u64 = 0;
let mut prev_cr: u64 = 0;
let mut prev_acr: u64 = 0;
let span = limit.wrapping_sub(128);
while base <= stop_lim && row_start <= stop_lim {
let burst_end = if stop_lim.wrapping_sub(row_start) > span {
row_start.wrapping_add(span)
} else {
stop_lim
};
if base > burst_end {
break;
}
let mut last_nl_base: u64 = 0;
let mut last_nl_mask: u64 = 0;
let mut last_rlf: u64 = 0;
let mut last_rcr: u64 = 0;
let mut last_anl: u64 = 0;
let mut last_lprev: u64 = 0;
let mut bailed = false;
while base <= burst_end && base <= lim64 {
let v = U8x64::load(data, base as usize);
let crv = v.eq(U8x64::splat(b'\r'));
if !allow_cr && crv.any() {
bailed = true;
break;
}
let q = v.eq(U8x64::splat(qch)).bitmask();
let lf = v.eq(U8x64::splat(b'\n')).bitmask();
let d = v.eq(U8x64::splat(dch)).bitmask();
let in_q = prefix_xor_carry(q, prev_in_q);
let unq = !in_q;
let rlf = lf & unq;
let cr: u64 = if allow_cr {
crv.bitmask()
} else {
0
};
let rcr: u64 = if allow_cr {
cr & unq
} else {
0
};
let rsep = (d & unq) | rlf | rcr;
let q_open = q & in_q;
let q_close = q & unq;
if quote_faults(q_open, rsep, prev_sep, (q_close << 1) | prev_close) != 0 {
bailed = true;
break;
}
let rec_end = if allow_cr {
rcr | (rlf & !((rcr << 1) | prev_cr))
} else {
rlf
};
let add = rec_end.count_ones() as u64;
if capped && add > max_rows.wrapping_sub(rows) {
bailed = true;
break;
}
rows = rows.wrapping_add(add);
let has = rec_end != 0;
last_nl_base = if has {
base
} else {
last_nl_base
};
last_nl_mask = if has {
rec_end
} else {
last_nl_mask
};
if allow_cr {
last_rlf = if has {
rlf
} else {
last_rlf
};
last_rcr = if has {
rcr
} else {
last_rcr
};
}
if track {
let prev_tot = lines_total;
let anl = if allow_cr {
cr | (lf & !((cr << 1) | prev_acr))
} else {
lf
};
lines_total = prev_tot.wrapping_add(anl.count_ones() as u64);
last_anl = if has {
anl
} else {
last_anl
};
last_lprev = if has {
prev_tot
} else {
last_lprev
};
}
prev_in_q = 0u64.wrapping_sub(in_q >> 63);
prev_sep = rsep >> 63;
prev_close = q_close >> 63;
if allow_cr {
prev_cr = rcr >> 63;
if track {
prev_acr = cr >> 63;
}
}
base = base.wrapping_add(64);
}
if last_nl_mask == 0 {
break;
}
let top = 63u64.wrapping_sub(last_nl_mask.leading_zeros() as u64);
row_start = if allow_cr {
next_after_nl_masks(data, last_rlf, last_rcr, top, last_nl_base.wrapping_add(top))
} else {
last_nl_base.wrapping_add(top).wrapping_add(1)
};
if track {
row_line = last_lprev.wrapping_add((last_anl & rt::u64_::mask_below(top.wrapping_add(1))).count_ones() as u64);
}
if bailed {
break;
}
}
(row_start, rows, row_line)
}

/// Pure linear 64-byte structural bitmask record counter with zero per-field dispatch or unescaping.
/// Uses 256B and 64B quote-free SIMD newline-popcount fast paths whenever `has_quote == 0`.
pub(crate) fn count_rows_core<L: LinePolicy, I: Checkpoints>(data: &[u8], start_at: u64, start_line: u64, o: Options, eof: bool, lines: &L, cursor: &mut CheckpointCursor, out: &mut I) -> Result<CountResult, Error> {
if start_at >= data.len() as u64 {
return Ok(CountResult { consumed: start_at, rows: 0, line: start_line });
}
let track_line = LinePolicy::enabled(lines);
let indexing = Checkpoints::enabled(out);
let rem_total = (data.len() as u64).wrapping_sub(start_at);
if is_bad_opts(rem_total, o) || (!eof && rem_total < 65) {
return count_tail_exact(data, start_at, start_line, o, 0, eof, cursor, out);
}
let dch = o.delimiter;
let qch = o.quote;
let strict = o.strict_quotes;
let max_field = o.max_field_bytes;
let max_fields = o.max_fields_per_row;
let field_lim = max_field.wrapping_sub(64);
let stop_lim = if eof {
(data.len() as u64).wrapping_sub(64)
} else {
(data.len() as u64).wrapping_sub(65)
};
let mut base = start_at;
let mut row_start = start_at;
let mut last_sep_pos = start_at;
let mut row_fields: u64 = 0;
let mut rows: u64 = 0;
let mut row_line = start_line;
let mut lines_total = start_line;
let mut anchor = LineOrigin { at: start_at, line: start_line };
let mut carry: QuoteCarry = QuoteCarry::Closed;
let mut flags: u64 = F_SEP;
let mut qfree = false;
let mut saw_quote = false;
let burst_lim = if max_field < max_fields {
max_field
} else {
max_fields
};
if (!indexing || cursor.next > 0) && burst_lim > 128 && base <= stop_lim {
let sniff_end = if (data.len() as u64).wrapping_sub(base) > 512 {
base.wrapping_add(512)
} else {
data.len() as u64
};
if rt::bytes::find_byte(data, base, sniff_end, qch) < sniff_end {
saw_quote = true;
let has_cr = rt::bytes::find_byte(data, base, sniff_end, b'\r') < sniff_end;
let max_r = if indexing {
cursor.next
} else {
ALL
};
let (rs, r_add, rl) = if has_cr {
count_quoted_burst(data, base, row_line, stop_lim, dch, qch, burst_lim, max_r, lines, &AnyCr {  }, out)
} else {
count_quoted_burst(data, base, row_line, stop_lim, dch, qch, burst_lim, max_r, lines, &NoCr {  }, out)
};
if r_add > 0 {
base = rs;
row_start = rs;
last_sep_pos = rs;
rows = rows.wrapping_add(r_add);
if track_line {
row_line = rl;
lines_total = rl;
}
}
}
}
while base <= stop_lim {
// 256-byte quote-free / CR-free SIMD newline popcount burst (adaptive: only after a clean 64B block).
if qfree && matches!(carry, QuoteCarry::Closed) && (flags & (F_PCR | F_ACR)) == 0 && base.wrapping_add(256) <= stop_lim.wrapping_add(1) && max_fields > 256 && row_fields < max_fields.wrapping_sub(256) && max_field > 320 && base.wrapping_sub(last_sep_pos) <= max_field.wrapping_sub(320) {
let w0_: &[_; 256] = rt::window(data, base);
let b0 = U8x64::load(w0_, 0);
let b1 = U8x64::load(w0_, 64);
let b2 = U8x64::load(w0_, 128);
let b3 = U8x64::load(w0_, 192);
let qv = b0.eq(U8x64::splat(qch)) | b1.eq(U8x64::splat(qch)) | b2.eq(U8x64::splat(qch)) | b3.eq(U8x64::splat(qch));
let crv = b0.eq(U8x64::splat(b'\r')) | b1.eq(U8x64::splat(b'\r')) | b2.eq(U8x64::splat(b'\r')) | b3.eq(U8x64::splat(b'\r'));
if !(qv | crv).any() {
let lf0 = b0.eq(U8x64::splat(b'\n')).bitmask();
let lf1 = b1.eq(U8x64::splat(b'\n')).bitmask();
let lf2 = b2.eq(U8x64::splat(b'\n')).bitmask();
let lf3 = b3.eq(U8x64::splat(b'\n')).bitmask();
let add = (lf0.count_ones() as u64).wrapping_add(lf1.count_ones() as u64).wrapping_add(lf2.count_ones() as u64).wrapping_add(lf3.count_ones() as u64);
if !indexing || cursor.next >= rows.wrapping_add(add) {
if add != 0 {
rows = rows.wrapping_add(add);
if track_line {
lines_total = lines_total.wrapping_add(add);
row_line = lines_total;
}
let last_pos: u64 = if lf3 != 0 {
base.wrapping_add(192).wrapping_add(63u64.wrapping_sub(lf3.leading_zeros() as u64)).wrapping_add(1)
} else if lf2 != 0 {
base.wrapping_add(128).wrapping_add(63u64.wrapping_sub(lf2.leading_zeros() as u64)).wrapping_add(1)
} else if lf1 != 0 {
base.wrapping_add(64).wrapping_add(63u64.wrapping_sub(lf1.leading_zeros() as u64)).wrapping_add(1)
} else {
base.wrapping_add(63u64.wrapping_sub(lf0.leading_zeros() as u64)).wrapping_add(1)
};
row_start = last_pos;
last_sep_pos = last_pos;
row_fields = base.wrapping_add(256).wrapping_sub(last_pos);
} else {
row_fields = row_fields.wrapping_add(256);
}
flags = if (lf3 >> 63) != 0 || data[base.wrapping_add(255) as usize] == dch {
F_SEP
} else {
0
};
base = base.wrapping_add(256);
continue;
}
}
qfree = false;
}
if matches!(carry, QuoteCarry::Inside) && last_sep_pos.wrapping_add(64) <= base && base.wrapping_sub(last_sep_pos) <= field_lim {
let (nb, add_l, nacr) = skip_quoted_64(data, base, last_sep_pos, stop_lim, field_lim, qch, (flags >> 3) & 1, track_line);
if nb != base {
if track_line {
lines_total = lines_total.wrapping_add(add_l);
}
flags = nacr << 3;
base = nb;
if base > stop_lim {
break;
}
}
}
if indexing && saw_quote && !qfree && matches!(carry, QuoteCarry::Closed) && row_start == base && (flags & (F_PCR | F_ACR)) == 0 && burst_lim > 128 && cursor.next > rows && cursor.next.wrapping_sub(rows) >= 16 {
let (rs, r_add, rl) = count_quoted_burst(data, base, row_line, stop_lim, dch, qch, burst_lim, cursor.next.wrapping_sub(rows), lines, &NoCr {  }, out);
if r_add > 0 {
base = rs;
row_start = rs;
last_sep_pos = rs;
rows = rows.wrapping_add(r_add);
if track_line {
row_line = rl;
lines_total = rl;
}
continue;
}
}
let v = U8x64::load(data, base as usize);
let q = v.eq(U8x64::splat(qch)).bitmask();
if indexing && q != 0 {
saw_quote = true;
}
let lf = v.eq(U8x64::splat(b'\n')).bitmask();
let cr = v.eq(U8x64::splat(b'\r')).bitmask();
// 64-byte quote-free / CR-free fast path (skips delimiter SIMD compare completely).
if matches!(carry, QuoteCarry::Closed) && (flags & (F_PCR | F_ACR)) == 0 && (q | cr) == 0 && max_fields > 64 && row_fields < max_fields.wrapping_sub(64) && base.wrapping_sub(last_sep_pos) <= field_lim {
if lf != 0 {
block_checkpoints(cursor, out, data, base, lf, 0, lf, rows, row_start);
let add = lf.count_ones() as u64;
rows = rows.wrapping_add(add);
if track_line {
lines_total = lines_total.wrapping_add(add);
row_line = lines_total;
}
let top = 63u64.wrapping_sub(lf.leading_zeros() as u64);
row_start = base.wrapping_add(top).wrapping_add(1);
last_sep_pos = row_start;
row_fields = 63u64.wrapping_sub(top);
} else {
row_fields = row_fields.wrapping_add(64);
}
flags = if (lf >> 63) != 0 || data[base.wrapping_add(63) as usize] == dch {
F_SEP
} else {
0
};
qfree = true;
base = base.wrapping_add(64);
continue;
}
qfree = false;
let delim = v.eq(U8x64::splat(dch)).bitmask();
let prev_sep = (flags >> 1) & 1;
let prev_cr = (flags >> 2) & 1;
let mut real_d = delim;
let mut real_lf = lf;
let mut real_cr = cr;
let mut next_carry: QuoteCarry = QuoteCarry::Closed;
let mut bad: u64 = 0;
if !(matches!(carry, QuoteCarry::Closed) && plain_quotes(q, delim | lf | cr, prev_sep, strict)) {
let step = quote_block_step(BlockMasks { delim, quote: q, lf, cr }, carry);
real_d = step.real_delim;
real_lf = step.real_lf;
real_cr = step.real_cr;
bad = quote_faults(step.q_open, step.real_sep, prev_sep, step.after_q_close);
next_carry = step.next;
}
// Fast LF-only quoted path (no CR, conservative bounds well inside limits).
if bad == 0 && cr == 0 && (flags & (F_PCR | F_ACR)) == 0 && max_fields > 64 && row_fields < max_fields.wrapping_sub(64) && base.wrapping_sub(last_sep_pos) <= field_lim {
let real_sep = real_d | real_lf;
let prev_total = lines_total;
if track_line && lf != 0 {
lines_total = prev_total.wrapping_add(lf.count_ones() as u64);
}
if real_lf != 0 {
block_checkpoints(cursor, out, data, base, real_lf, 0, real_lf, rows, row_start);
rows = rows.wrapping_add(real_lf.count_ones() as u64);
let top = 63u64.wrapping_sub(real_lf.leading_zeros() as u64);
if track_line {
row_line = if lf == real_lf {
lines_total
} else {
prev_total.wrapping_add((lf & rt::u64_::mask_below(top.wrapping_add(1))).count_ones() as u64)
};
}
row_start = base.wrapping_add(top).wrapping_add(1);
row_fields = 63u64.wrapping_sub(top);
} else {
row_fields = row_fields.wrapping_add(64);
}
if real_sep != 0 {
last_sep_pos = base;
}
carry = next_carry;
flags = (real_sep >> 63) << 1;
base = base.wrapping_add(64);
continue;
}
let d_cnt = real_d.count_ones() as u64;
let field_over = base > last_sep_pos && base.wrapping_sub(last_sep_pos) > field_lim;
let cols_over = row_fields.wrapping_add(d_cnt) >= max_fields;
if bad != 0 || field_over || cols_over {
let exact = if track_line {
row_line
} else {
line_at(data, anchor.at, anchor.line, row_start)
};
let mut cur_tmp = Cursor::new(row_start, exact);
let mut skip = NoopSink {  };
let stepped: Option<Row> = match cur_tmp.scan_row(data, exact_line_opts(o), &mut skip) { Ok(v) => v, Err(Error::UnclosedQuote { line, offset }) => {
if !eof {
return Ok(CountResult { consumed: row_start, rows, line: row_line });
}
return Err(Error::UnclosedQuote { line, offset });
}, Err(e) => return Err(e), };
match stepped {
None => return Ok(CountResult { consumed: row_start, rows, line: row_line }),
Some(r) => {
if !row_is_complete(data, r.next, o, eof) {
return Ok(CountResult { consumed: row_start, rows, line: row_line });
}
record_checkpoint(cursor, out, rows, row_start);
rows = rows.wrapping_add(1);
row_start = r.next;
if track_line {
row_line = r.line;
lines_total = r.line;
} else {
anchor = LineOrigin { at: r.next, line: r.line };
}
last_sep_pos = r.next;
row_fields = 0;
carry = QuoteCarry::Closed;
flags = F_SEP;
base = r.next;
continue;
},
}
}
let real_sep = real_d | real_lf | real_cr;
let rec_end = real_cr | (real_lf & !((real_cr << 1) | prev_cr));
let prev_total = lines_total;
let all_nl = if track_line {
cr | (lf & !((cr << 1) | ((flags >> 3) & 1)))
} else {
0
};
if track_line {
lines_total = prev_total.wrapping_add(all_nl.count_ones() as u64);
}
if rec_end != 0 {
block_checkpoints(cursor, out, data, base, real_lf, real_cr, rec_end, rows, row_start);
rows = rows.wrapping_add(rec_end.count_ones() as u64);
let top = 63u64.wrapping_sub(rec_end.leading_zeros() as u64);
if track_line {
row_line = prev_total.wrapping_add((all_nl & rt::u64_::mask_below(top.wrapping_add(1))).count_ones() as u64);
}
row_start = next_after_nl_masks(data, real_lf, real_cr, top, base.wrapping_add(top));
row_fields = (real_d & (ALL << (top & 63))).count_ones() as u64;
} else {
row_fields = row_fields.wrapping_add(d_cnt);
}
if real_sep != 0 {
last_sep_pos = base.wrapping_add(63u64.wrapping_sub(real_sep.leading_zeros() as u64)).wrapping_add(1);
}
carry = next_carry;
flags = ((real_sep >> 63) << 1) | ((real_cr >> 63) << 2) | ((cr >> 63) << 3);
base = base.wrapping_add(64);
}
if indexing || !eof {
return count_tail_exact(data, row_start, row_line, o, rows, eof, cursor, out);
}
let rem = (data.len() as u64).wrapping_sub(base);
if rem == 0 {
if matches!(carry, QuoteCarry::Inside) || (row_start < data.len() as u64 && (data.len() as u64).wrapping_sub(last_sep_pos) > max_field) {
let from_line = if track_line {
row_line
} else {
line_at(data, anchor.at, anchor.line, row_start)
};
return count_tail_exact(data, row_start, from_line, o, rows, true, cursor, out);
}
if row_start < data.len() as u64 {
rows = rows.wrapping_add(1);
if track_line {
row_line = lines_total;
}
}
return Ok(CountResult { consumed: data.len() as u64, rows, line: row_line });
}
let mut tail: [u8; 64] = [0u8; 64];
for i in 0..rem {
tail[i as usize] = data[base.wrapping_add(i) as usize];
}
let vt = U8x64::from_array(tail);
let live = rt::u64_::mask_below(rem);
let delim = vt.eq(U8x64::splat(dch)).bitmask() & live;
let q = vt.eq(U8x64::splat(qch)).bitmask() & live;
let lf = vt.eq(U8x64::splat(b'\n')).bitmask() & live;
let cr = vt.eq(U8x64::splat(b'\r')).bitmask() & live;
let prev_sep = (flags >> 1) & 1;
let prev_cr = (flags >> 2) & 1;
let step = quote_block_step(BlockMasks { delim, quote: q, lf, cr }, carry);
let real_d = step.real_delim;
let real_lf = step.real_lf;
let real_cr = step.real_cr;
let real_sep = step.real_sep;
let after_q_close = step.after_q_close & live;
let bad = quote_faults(step.q_open, real_sep, prev_sep, after_q_close);
let end_in_q = matches!(step.next, QuoteCarry::Inside);
let field_over = base > last_sep_pos && base.wrapping_sub(last_sep_pos) > field_lim;
let cols_over = row_fields.wrapping_add(real_d.count_ones() as u64) >= max_fields;
if bad != 0 || end_in_q || field_over || cols_over {
let from_line = if track_line {
row_line
} else {
line_at(data, anchor.at, anchor.line, row_start)
};
return count_tail_exact(data, row_start, from_line, o, rows, true, cursor, out);
}
let rec_end = real_cr | (real_lf & !((real_cr << 1) | prev_cr));
if track_line {
let all_nl = cr | (lf & !((cr << 1) | ((flags >> 3) & 1)));
lines_total = lines_total.wrapping_add(all_nl.count_ones() as u64);
}
if rec_end != 0 {
rows = rows.wrapping_add(rec_end.count_ones() as u64);
let top = 63u64.wrapping_sub(rec_end.leading_zeros() as u64);
row_start = next_after_nl_masks(data, real_lf, real_cr, top, base.wrapping_add(top));
}
if row_start < data.len() as u64 {
rows = rows.wrapping_add(1);
}
Ok(CountResult { consumed: data.len() as u64, rows, line: if track_line {
lines_total
} else {
row_line
} })
}

/// Record checkpoint byte offsets in `offsets` for every row `r` with `(row_base + r) % stride == 0`
/// using the 64-byte SIMD structural scanner (and quote-free newline popcount fast path).
/// When `eof` is `false`, stops cleanly before any potentially split trailing record.
pub fn index_rows_prefix(data: &[u8], start_at: u64, start_line: u64, o: Options, eof: bool, stride: u64, row_base: u64, abs_base: u64, offsets: &mut Vec<u64>) -> Result<CountResult, Error> {
if stride == 0 || start_at >= data.len() as u64 {
return Ok(CountResult { consumed: start_at, rows: 0, line: start_line });
}
let rem = row_base % stride;
let mut cursor = CheckpointCursor { next: if rem == 0 {
0
} else {
stride.wrapping_sub(rem)
}, stride, base: abs_base };
count_rows_core(data, start_at, start_line, o, eof, &EagerLinePolicy {  }, &mut cursor, offsets)
}

#[inline]
pub(crate) fn count_only<L: LinePolicy>(data: &[u8], at: u64, line: u64, opts: Options, eof: bool, lines: &L) -> Result<CountResult, Error> {
let mut cursor = CheckpointCursor { next: 0, stride: 0, base: 0 };
let mut skip = NoopSink {  };
count_rows_core(data, at, line, opts, eof, lines, &mut cursor, &mut skip)
}

/// Count complete records starting at `at` (1-based `line`) for chunked streaming counters.
/// When `eof` is `false`, stops at a safe row boundary before any potentially split trailing record.
pub fn count_rows_prefix(data: &[u8], at: u64, line: u64, opts: Options, eof: bool) -> Result<CountResult, Error> {
count_only(data, at, line, opts, eof, &EagerLinePolicy {  })
}

/// How many records `data` holds, with zero heap allocation. Quoted newlines are not records.
pub fn count_rows(data: &[u8], opts: Options) -> Result<u64, Error> {
let n = data.len() as u64;
if n == 0 {
return Ok(0);
}
if can_probe(opts) {
let qch = opts.quote;
if n < 256 && n <= opts.max_field_bytes && n < opts.max_fields_per_row {
let (cut, rows, hit_end) = plain_count_prefix(data, qch);
if hit_end {
return Ok(if data[n.wrapping_sub(1) as usize] == b'\n' {
rows
} else {
rows.wrapping_add(1)
});
}
if cut > 0 {
return Ok(rows.wrapping_add(count_only(data, cut, 1u64.wrapping_add(rows), opts, true, &LazyLinePolicy {  })?.rows));
}
} else if n >= 256 {
let hit = rt::bytes::find_byte2(data, 0, 256, qch, b'\r');
if hit == 256 || (data[hit as usize] == b'\r' && rt::bytes::find_byte(data, hit, 256, qch) == 256) {
let has_cr = hit < 256;
let end = bounded_end(data, opts, has_cr);
if end > 0 {
let (cut, rows, _) = if has_cr {
plain_count_crlf_prefix(&data[..end as usize], qch)
} else {
plain_count_prefix(&data[..end as usize], qch)
};
if cut == n {
return Ok(rows);
}
if cut > 0 {
return Ok(rows.wrapping_add(count_only(data, cut, 1u64.wrapping_add(rows), opts, true, &LazyLinePolicy {  })?.rows));
}
}
}
}
}
Ok(count_only(data, 0, 1, opts, true, &LazyLinePolicy {  })?.rows)
}
