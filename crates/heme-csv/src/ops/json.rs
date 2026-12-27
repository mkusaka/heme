//! `apps/bcsv/ops/json.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum JsonShape {
Array,
Object,
}

/// Pre-encoded disambiguated JSON key prefixes (`{"k0":`, `,"k1":`, ...) plus fused opening-quote
/// prefixes (`{"k0":"`, `","k1":"`, ...) built once on header setup. Invalid UTF-8 in headers is
/// deferred until the first non-blank data row so header-only files keep exact exit-0 parity.
#[derive(Debug)]
pub(crate) struct JsonHeader {
pub shape: JsonShape,
pub ncols: u64,
pub has_err: bool,
pub err_line: u64,
pub err_at: u64,
pub has_extra_collision: bool,
pub extra_lo: Vec<u64>,
pub extra_hi: Vec<u64>,
pub buf: Bytes,
pub starts: Vec<u64>,
pub ends: Vec<u64>,
pub qbuf: Bytes,
pub qoffs: Vec<u64>,
pub row_overhead: u64,
}

pub(crate) fn json_header_empty(shape: JsonShape) -> JsonHeader {
JsonHeader { shape, ncols: 0, has_err: false, err_line: 1, err_at: 0, has_extra_collision: false, extra_lo: Vec::new(), extra_hi: Vec::new(), buf: Bytes::new(), starts: Vec::new(), ends: Vec::new(), qbuf: Bytes::new(), qoffs: Vec::new(), row_overhead: 4 }
}

pub(crate) fn json_header_build(data: &[u8], hdr: &Vec<heme_csv_lib::FieldSpan>, opts: heme_csv_lib::Options) -> JsonHeader {
let k: u64 = hdr.len() as u64;
if k == 0 {
return json_header_empty(JsonShape::Object);
}
let mut has_err: bool = false;
let mut err_line: u64 = 1;
let mut err_at: u64 = 0;
let names: Vec<Str> = match disambiguate_headers(data, hdr, opts) { Ok(v) => v, Err(BadUtf8::Invalid { line, at }) => {
has_err = true;
err_line = line;
err_at = at;
Vec::new()
}, };
if has_err {
let mut h = json_header_empty(JsonShape::Object);
h.ncols = k;
h.has_err = true;
h.err_line = err_line;
h.err_at = err_at;
return h;
}
let mut raw_extras: Vec<u64> = Vec::new();
let mut buf: Bytes = Bytes::with_capacity((k * 16 + 16) as usize);
let mut qbuf: Bytes = Bytes::with_capacity((k * 18 + 16) as usize);
let mut starts: Vec<u64> = Vec::with_capacity(k as usize);
let mut ends: Vec<u64> = Vec::with_capacity(k as usize);
let mut qoffs: Vec<u64> = Vec::with_capacity((k + 1) as usize);
for i in 0..k {
let name = &names[i as usize];
if let Some(num) = parse_canonical_extra_num(name) {
raw_extras.push(num);
}
let s: u64 = buf.len() as u64;
rt::push_byte(&mut buf, if i == 0 {
123
} else {
44
});
rt::json::push_str(&mut buf, name);
rt::push_byte(&mut buf, 58);
let e: u64 = buf.len() as u64;
starts.push(s);
ends.push(e);
qoffs.push(qbuf.len() as u64);
if i > 0 {
rt::push_byte(&mut qbuf, 34);
}
rt::push_bytes(&mut qbuf, &buf[s as usize..e as usize]);
rt::push_byte(&mut qbuf, 34);
}
let qtot: u64 = qbuf.len() as u64;
qoffs.push(qtot);
// Pad 32 zero bytes so `u8x32.load(hv, ks)` is always in bounds for every `ks < qtot`.
for _p in 0u64..32 {
rt::push_byte(&mut qbuf, 0);
}
let (extra_lo, extra_hi) = merge_extra_runs(raw_extras);
let has_extra_collision: bool = !extra_lo.is_empty();
let row_overhead: u64 = qtot + 4;
JsonHeader { ncols: k, has_err, err_line, err_at, has_extra_collision, extra_lo, extra_hi, buf, starts, ends, qbuf, qoffs, row_overhead, shape: JsonShape::Object }
}

/// Parses the canonical decimal `u64` suffix of `"_extra_<n>"` (no leading zeros except `"0"`, no
/// overflow), matching the exact keys emitted by `emit_extra_key`.
pub(crate) fn parse_canonical_extra_num(name: &str) -> Option<u64> {
if name.len() <= 7 || !name.starts_with("_extra_") {
return None;
}
let first: u8 = name.as_bytes()[7];
if first == b'0' {
return if name.len() == 8 {
Some(0)
} else {
None
};
}
if first < b'1' || first > b'9' {
return None;
}
let mut acc: u64 = (first - b'0') as u64;
for i in 8u64..name.len() as u64 {
let b: u8 = name.as_bytes()[i as usize];
if b < b'0' || b > b'9' {
return None;
}
let d: u64 = (b - b'0') as u64;
if acc > (u64::MAX - d) / 10 {
return None;
}
acc = acc * 10 + d;
}
Some(acc)
}

pub(crate) fn merge_extra_runs(raw_in: Vec<u64>) -> (Vec<u64>, Vec<u64>) {
let mut raw: Vec<u64> = raw_in;
let m: u64 = raw.len() as u64;
if m == 0 {
return (Vec::new(), Vec::new());
}
if m > 1 {
rt::sure(rt::vec_::sort_by(&mut raw, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.cmp(&b)) }));
}
let mut los: Vec<u64> = Vec::with_capacity(m as usize);
let mut his: Vec<u64> = Vec::with_capacity(m as usize);
let mut cur_lo: u64 = raw[0];
let mut cur_hi: u64 = raw[0];
for i in 1u64..m {
let v: u64 = raw[i as usize];
if cur_hi == u64::MAX || v <= cur_hi + 1 {
if v > cur_hi {
cur_hi = v;
}
} else {
los.push(cur_lo);
his.push(cur_hi);
cur_lo = v;
cur_hi = v;
}
}
los.push(cur_lo);
his.push(cur_hi);
(los, his)
}

pub(crate) fn emit_extra_key(out: &mut Out, jh: &JsonHeader, next_num: u64) -> u64 {
let mut n: u64 = next_num;
if jh.has_extra_collision {
let mut lo: u64 = 0;
let mut hi: u64 = jh.extra_hi.len() as u64;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
if jh.extra_hi[mid as usize] < n {
lo = mid + 1;
} else {
hi = mid;
}
}
if lo < jh.extra_lo.len() as u64 && jh.extra_lo[lo as usize] <= n {
n = jh.extra_hi[lo as usize] + 1;
}
}
out.ensure(34);
out.push_byte(if jh.ncols == 0 && next_num == 1 {
b'{'
} else {
b','
});
out.push_str("\"_extra_");
out.push_u64(n);
out.push_str("\":");
n + 1
}

/// Encode `field` as a JSON string into `out` while tracking exact 1-based line numbers across
/// multiline quoted fields and rolling back `out.len` to `row_out_save` on invalid UTF-8.
pub(crate) fn push_json_field_tracked(out: &mut Out, field: &[u8], quoting: heme_csv_lib::Quoting, utf8_ok: bool, cur_line: &mut u64, row_out_save: u64, has_err: &mut bool, err_line: &mut u64, err_at: &mut u64) {
if utf8_ok {
out_push_json_valid(out, field);
} else {
match out_push_json_range(out, field, 0, field.len() as u64) { Ok(()) => {}, Err(Malformed { at }) => {
let stop: u64 = if at <= field.len() as u64 {
at
} else {
field.len() as u64
};
out.len = row_out_save;
*has_err = true;
*err_line = *cur_line + count_line_breaks(field, 0, stop);
*err_at = at;
return;
}, };
}
if !matches!(quoting, heme_csv_lib::Quoting::Plain) && has_any(field, 10, 13, 13) {
*cur_line += count_line_breaks(field, 0, field.len() as u64);
}
}

/// For an ASCII or pre-validated UTF-8 block without backslashes, CR or other control
/// characters, only quotes and LF need JSON escaping. In a valid quoted field a pair of
/// CSV quotes takes exactly the same space as the JSON escape. Write it
/// directly, without decoding the entire field to scratch first.
#[derive(Clone, Copy, Debug)]
pub enum JsonText {
General,
Ascii,
}

#[inline]
pub fn json_key(s: &mut JsonSink) {
if s.col < s.jhdr.ncols {
let start = s.jhdr.starts[s.col as usize];
{ let len = s.jhdr.ends[s.col as usize] - start; s.out.append(&s.jhdr.buf, start, len) }
} else if matches!(s.jhdr.shape, JsonShape::Array) {
{ let x = if s.col == 0 {
b'['
} else {
b','
}; s.out.push_byte(x) }
} else {
s.extra_n = { let next_num = s.extra_n; emit_extra_key(&mut s.out, &s.jhdr, next_num) };
}
}

/// Append the body of an ASCII or pre-validated UTF-8 JSON string (without surrounding quotes) into `out`, escaping
/// `"` (consuming `q_step` input bytes) as `\"` and `\n` as `\n`. Returns newlines consumed.
pub(crate) fn write_json_ascii_body(out: &mut Out, field: &[u8], q_step: u64) -> u64 {
let n: u64 = field.len() as u64;
if n == 0 {
return 0;
}
let max_add: u64 = n.wrapping_mul(2);
let base: u64 = out.len;
out.ensure(max_add);
let dst = &mut out.b[base as usize..base.wrapping_add(max_add) as usize];
let mut pos: u64 = 0;
let mut at: u64 = 0;
let mut lines: u64 = 0;
while at < n {
let stop = rt::bytes::find_byte2(field, at, n, 34, 10);
let run = stop.wrapping_sub(at);
if run > 0 {
pos = copy_into(dst, pos, field, at, run);
}
if stop == n {
break;
}
if field[stop as usize] == 10 {
store_u16_le(dst, pos, 0x6e5c);
pos = pos.wrapping_add(2);
lines = lines.wrapping_add(1);
at = stop.wrapping_add(1);
} else {
store_u16_le(dst, pos, 0x225c);
pos = pos.wrapping_add(2);
at = stop.wrapping_add(q_step);
}
}
out.len = base.wrapping_add(pos);
lines
}

pub fn json_quoted_ascii(s: &mut JsonSink, field: &[u8], quoting: heme_csv_lib::Quoting) {
// A bare quote in a permissive plain field is a single byte.
let q_step: u64 = if matches!(quoting, heme_csv_lib::Quoting::Escaped) {
2
} else {
1
};
s.out.push_byte(34);
s.cur_line += write_json_ascii_body(&mut s.out, field, q_step);
s.out.push_byte(34);
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlankRow {
Skip,
Emit,
}

/// Streaming `FieldSink` for `to-json`: decodes general fields through `StreamReader`,
/// emits keyed JSON objects (or JSON arrays under `--no-headers`), handles blank rows per `blank`,
/// preserves duplicate headers and ragged `_extra_N` fields, and records exact 1-based line on `BadUtf8`.
#[derive(Debug)]
pub(crate) struct JsonSink {
pub out: Out,
pub jhdr: JsonHeader,
pub(crate) blank: BlankRow,
pub text: JsonText,
pub chunk_utf8_ok: bool,
pub q_open: bool,
pub col: u64,
pub extra_n: u64,
pub cur_line: u64,
pub row_line_start: u64,
pub row_out_save: u64,
pub has_err: bool,
pub err_line: u64,
pub err_at: u64,
}

pub(crate) fn json_sink_with(blank: BlankRow) -> JsonSink {
JsonSink { out: Out::new(), jhdr: json_header_empty(JsonShape::Array), blank, col: 0, extra_n: 1, cur_line: 1, row_out_save: 0, has_err: false, err_line: 1, err_at: 0, text: JsonText::General, chunk_utf8_ok: false, q_open: false, row_line_start: 1 }
}

pub fn json_sink() -> JsonSink {
json_sink_with(BlankRow::Skip)
}

impl heme_csv_lib::FieldSink for JsonSink {
#[inline]
fn unescape(&self) -> bool {
matches!(self.text, JsonText::General)
}
fn on_field(&mut self, field: &[u8], _opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
if self.has_err {
return;
}
if self.col == 0 {
self.row_out_save = self.out.len;
if self.jhdr.has_err {
self.has_err = true;
self.err_line = self.jhdr.err_line;
self.err_at = self.jhdr.err_at;
return;
}
}
json_key(self);
if matches!(self.text, JsonText::Ascii) {
if matches!(span.quoting, heme_csv_lib::Quoting::Plain) && !has_any(field, b'"', b'"', b'"') {
wrap_quoted_raw(&mut self.out, field, 0, field.len() as u64, b'"');
} else {
json_quoted_ascii(self, field, span.quoting);
}
} else {
{ let utf8_ok = self.chunk_utf8_ok; let row_out_save = self.row_out_save; push_json_field_tracked(&mut self.out, field, span.quoting, utf8_ok, &mut self.cur_line, row_out_save, &mut self.has_err, &mut self.err_line, &mut self.err_at) };
}
self.col += 1;
}
fn on_row(&mut self, row: heme_csv_lib::Row) {
if self.has_err {
return;
}
if row.fields == 0 {
if matches!(self.blank, BlankRow::Emit) {
self.out.push_str("[]\n");
}
self.col = 0;
self.cur_line = row.line;
return;
}
let k: u64 = self.jhdr.ncols;
if matches!(self.jhdr.shape, JsonShape::Array) {
self.out.push_u16_le(0x0a5d); // "]\n"
} else {
let mut c: u64 = self.col;
if c < k {
let hv = &self.jhdr.buf[..];
while c < k {
let ks: u64 = self.jhdr.starts[c as usize];
let ke: u64 = self.jhdr.ends[c as usize];
self.out.append(hv, ks, ke - ks);
self.out.push_u16_le(0x2222); // "\"\""
c += 1;
}
}
self.out.push_u16_le(0x0a7d); // "}\n"
}
self.col = 0;
self.extra_n = 1;
self.cur_line = row.line;
}
}

/// Streaming `FieldSink` for `dump`: emits canonical JSON arrays for every record (including `[]`
/// for blank lines) directly from `StreamReader`'s unescaped fields.
#[derive(Debug)]
pub(crate) struct DumpSink {
pub inner: JsonSink,
}

pub fn dump_sink() -> DumpSink {
DumpSink { inner: json_sink_with(BlankRow::Emit) }
}

impl heme_csv_lib::FieldSink for DumpSink {
#[inline]
fn unescape(&self) -> bool {
heme_csv_lib::FieldSink::unescape(&self.inner)
}
#[inline]
fn on_field(&mut self, field: &[u8], opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
heme_csv_lib::FieldSink::on_field(&mut self.inner, field, opts, span);
}
#[inline]
fn on_row(&mut self, row: heme_csv_lib::Row) {
heme_csv_lib::FieldSink::on_row(&mut self.inner, row);
}
}

impl heme_csv_lib::PlainSink for DumpSink {
fn accepts(&self) -> bool {
heme_csv_lib::PlainSink::accepts(&self.inner)
}
fn next_column(&self) -> Option<u64> {
heme_csv_lib::PlainSink::next_column(&self.inner)
}
fn on_plain_field(&mut self, field: &[u8]) {
heme_csv_lib::PlainSink::on_plain_field(&mut self.inner, field);
}
fn on_plain_row(&mut self, raw: &[u8], row: heme_csv_lib::Row) {
heme_csv_lib::PlainSink::on_plain_row(&mut self.inner, raw, row);
}
}

impl heme_csv_lib::QuotedSink for DumpSink {
fn accepts_quoted(&self) -> bool {
heme_csv_lib::QuotedSink::accepts_quoted(&self.inner)
}
#[inline(always)]
fn next_quoted_col(&self) -> Option<u64> {
heme_csv_lib::QuotedSink::next_quoted_col(&self.inner)
}
#[inline(always)]
fn on_quoted_field(&mut self, f: &[u8], sp: heme_csv_lib::FieldSpan, nq: bool) {
heme_csv_lib::QuotedSink::on_quoted_field(&mut self.inner, f, sp, nq);
}
#[inline(always)]
fn on_quoted_row(&mut self, raw: &[u8], hq: bool, row: heme_csv_lib::Row) {
heme_csv_lib::QuotedSink::on_quoted_row(&mut self.inner, raw, hq, row);
}
fn rollback_row(&mut self) {
heme_csv_lib::QuotedSink::rollback_row(&mut self.inner);
}
}

/// Quoted and plain runs share this input check. Reject every non-ASCII
/// byte, backslash and control byte except LF using `2x u8x32` (0 `%zmm`).
pub(crate) fn json_ascii(data: &[u8]) -> bool {
let k = scan_json_chunk(data, data.len() as u64, 34);
k == 1 || k == 2
}

/// Classify `data[0..end]` (ending at `'\n'` when `end > 0`) in one `2x u8x32` pass:
/// - `0`: backslash, disallowed control byte, bare CR, or quoted + CR
/// - `1`: ASCII-clean quoted LF (only `"` and `\n` need escaping)
/// - `2` / `3`: plain LF / CRLF-only ASCII
/// - `4` / `5`: plain LF / CRLF-only with non-ASCII bytes (caller checks `is_valid_utf8`)
/// - `6`: quoted LF with non-ASCII bytes (caller checks `is_valid_utf8`)
pub(crate) fn scan_json_chunk(data: &[u8], end: u64, quote: u8) -> u8 {
let mut at: u64 = 0;
let v32 = U8x32::splat(32);
let v128 = U8x32::splat(128);
let vnl = U8x32::splat(10);
let vcr = U8x32::splat(13);
let vbs = U8x32::splat(92);
let vq = U8x32::splat(quote);
let mut has_q: bool = false;
let mut has_cr: bool = false;
let mut has_hi: bool = false;
while end.wrapping_sub(at) >= 64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let b0 = (v0.lt(v32) & (!v0.eq(vnl)) & (!v0.eq(vcr))) | v0.eq(vbs);
let b1 = (v1.lt(v32) & (!v1.eq(vnl)) & (!v1.eq(vcr))) | v1.eq(vbs);
if (b0 | b1).any() {
return 0;
}
if (v0 | v1).ge(v128).any() {
has_hi = true;
}
if (v0.eq(vq) | v1.eq(vq)).any() {
has_q = true;
}
let cr0 = v0.eq(vcr).bitmask();
let cr1 = v1.eq(vcr).bitmask();
if (cr0 | cr1) != 0 {
has_cr = true;
let lf_m = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
if !crlf_mask_ok(data, end, at.wrapping_add(64), cr0, cr1, lf_m) {
return 0;
}
}
at = at.wrapping_add(64);
}
while at < end {
let b = data[at as usize];
if (b < 32 && b != 10 && b != 13) || b == 92 {
return 0;
}
if b >= 128 {
has_hi = true;
}
if b == quote {
has_q = true;
}
if b == 13 {
has_cr = true;
if at.wrapping_add(1) >= end || data[at.wrapping_add(1) as usize] != 10 {
return 0;
}
}
at = at.wrapping_add(1);
}
if has_q {
return if has_cr {
0
} else if has_hi {
6
} else {
1
};
}
if has_hi {
if has_cr {
5
} else {
4
}
} else if has_cr {
3
} else {
2
}
}

#[cold]
pub(crate) fn json_obj_emit_mid_slow(dst: &mut [u8], pos_in: u64, dlim: u64, hv: &[u8], ks: u64, klen: u64, data: &[u8], fstart: u64, flen: u64) -> Option<u64> {
let room = dlim.wrapping_sub(pos_in);
if klen > room || flen > room.wrapping_sub(klen) {
return None;
}
let pos = copy_into(dst, pos_in, hv, ks, klen);
Some(if flen > 0 {
copy_into(dst, pos, data, fstart, flen)
} else {
pos
})
}

#[cold]
pub(crate) fn json_obj_emit_last_slow(dst: &mut [u8], pos_in: u64, dlim: u64, hv: &[u8], qoffs: &[u64], k: u64, qtot: u64, ks: u64, klen: u64, data: &[u8], fstart: u64, flen: u64, c_next: u64) -> Option<u64> {
let mut pos = pos_in;
let tail_len = if c_next < k {
qtot.wrapping_sub(qoffs[c_next as usize])
} else {
0
};
let need_fixed = klen.wrapping_add(tail_len).wrapping_add(3);
let room = dlim.wrapping_sub(pos);
if need_fixed > room || flen > room.wrapping_sub(need_fixed) {
return None;
}
pos = copy_into(dst, pos, hv, ks, klen);
if flen > 0 {
pos = copy_into(dst, pos, data, fstart, flen);
}
if tail_len > 0 {
pos = copy_into(dst, pos, hv, qoffs[c_next as usize], tail_len);
}
store_u16_le(dst, pos, 0x7d22);
dst[pos.wrapping_add(2) as usize] = 10;
Some(pos.wrapping_add(3))
}

#[cold]
pub(crate) fn json_arr_emit_field_slow(dst: &mut [u8], pos_in: u64, dlim: u64, data: &[u8], fstart: u64, flen: u64, col: u64, close: bool) -> Option<u64> {
let mut pos = pos_in;
let room = dlim.wrapping_sub(pos);
let pfx: u64 = if col == 0 {
2
} else {
3
};
let fixed: u64 = if close {
pfx.wrapping_add(3)
} else {
pfx
};
if fixed > room || flen > room.wrapping_sub(fixed) {
return None;
}
if col == 0 {
store_u16_le(dst, pos, 0x225b);
pos = pos.wrapping_add(2);
} else {
store_u16_le(dst, pos, 0x2c22);
dst[pos.wrapping_add(2) as usize] = 34;
pos = pos.wrapping_add(3);
}
if flen > 0 {
pos = copy_into(dst, pos, data, fstart, flen);
}
if close {
store_u16_le(dst, pos, 0x5d22);
dst[pos.wrapping_add(2) as usize] = 10;
pos = pos.wrapping_add(3);
}
Some(pos)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct JsonPlainStep {
pub next: u64,
pub rows: u64,
pub pos: u64,
pub hit_extra: bool,
}

#[inline(always)]
pub(crate) fn json_copy_wild32(dst: &mut [u8], pos: u64, src: &[u8], from: u64) {
let v = U8x32::load(src, from as usize);
v.store(dst, pos as usize);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct JsonPlainSpec {
pub(crate) from: u64,
pub(crate) end: u64,
pub(crate) delim: u8,
pub(crate) strip_cr: bool,
pub(crate) k: u64,
pub(crate) is_obj: bool,
pub(crate) emit_empty: bool,
}

#[inline(always)]
pub(crate) fn json_arr_write_fast32(dst: &mut [u8], pos: u64, data: &[u8], fstart: u64, flen: u64, col: u64) -> u64 {
let p = if col == 0 {
store_u16_le(dst, pos, 0x225b);
pos.wrapping_add(2)
} else {
store_u32_le(dst, pos, 0x00222c22);
pos.wrapping_add(3)
};
json_copy_wild32(dst, p, data, fstart);
p.wrapping_add(flen)
}

#[inline(always)]
pub(crate) fn emit_json_plain_core(data: &[u8], hv: &[u8], qoffs: &[u64], spec: JsonPlainSpec, out: &mut Out) -> JsonPlainStep {
let dlim: u64 = out.b.len() as u64;
let dst = &mut out.b[..dlim as usize];
let dlim64: u64 = if dlim >= 64 {
dlim.wrapping_sub(64)
} else {
0
};
let mut pos: u64 = out.len;
if spec.is_obj && (spec.end > data.len() as u64 || spec.k.wrapping_add(1) > qoffs.len() as u64) {
return JsonPlainStep { next: spec.from, rows: 0, pos, hit_extra: false };
}
let mut row_start: u64 = spec.from;
let mut row_out_start: u64 = pos;
let mut fstart: u64 = spec.from;
let mut col: u64 = 0;
let mut rows: u64 = 0;
let mut base: u64 = spec.from;
let qtot: u64 = if spec.is_obj {
qoffs[spec.k as usize]
} else {
0
};
let vd = U8x32::splat(spec.delim);
let vnl = U8x32::splat(10);
let end96: u64 = if spec.end >= 96 {
spec.end.wrapping_sub(96)
} else {
0
};
if spec.end >= 96 && dlim >= 64 {
while base <= end96 {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let w1_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w1_, 0);
let v1 = U8x32::load(w1_, 32);
let nl = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
let d_all = v0.eq(vd).bitmask() as u64 | ((v1.eq(vd).bitmask() as u64) << 32u64);
let mut sep = nl | d_all;
while sep != 0 {
let bit = sep.trailing_zeros() as u64 & 63;
let bmask = 1u64.wrapping_shl(bit as u32);
sep = sep & sep.wrapping_sub(1);
let stop = base.wrapping_add(bit);
if (nl & bmask) == 0 {
let flen = stop.wrapping_sub(fstart);
if spec.is_obj {
if col >= spec.k {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: true };
}
let ks = qoffs[col as usize];
let klen = qoffs[col.wrapping_add(1) as usize].wrapping_sub(ks);
if klen <= 32 && flen <= 32 && pos <= dlim64 {
json_copy_wild32(dst, pos, hv, ks);
json_copy_wild32(dst, pos.wrapping_add(klen), data, fstart);
pos = pos.wrapping_add(klen.wrapping_add(flen));
} else {
let Some(np) = json_obj_emit_mid_slow(dst, pos, dlim, hv, ks, klen, data, fstart, flen) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
} else if flen <= 32 && pos <= dlim64 {
pos = json_arr_write_fast32(dst, pos, data, fstart, flen, col);
} else {
let Some(np) = json_arr_emit_field_slow(dst, pos, dlim, data, fstart, flen, col, false) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
col = col.wrapping_add(1);
fstart = stop.wrapping_add(1);
} else {
let rstop = if spec.strip_cr && stop > row_start && data[stop.wrapping_sub(1) as usize] == 13 {
stop.wrapping_sub(1)
} else {
stop
};
if row_start < rstop {
let flen = rstop.wrapping_sub(fstart);
if spec.is_obj {
if col >= spec.k {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: true };
}
let ks = qoffs[col as usize];
let klen = qoffs[col.wrapping_add(1) as usize].wrapping_sub(ks);
let c_next = col.wrapping_add(1);
if c_next == spec.k && klen <= 32 && flen <= 29 && pos <= dlim64 {
json_copy_wild32(dst, pos, hv, ks);
json_copy_wild32(dst, pos.wrapping_add(klen), data, fstart);
pos = pos.wrapping_add(klen.wrapping_add(flen));
store_u16_le(dst, pos, 0x7d22);
dst[pos.wrapping_add(2) as usize] = 10;
pos = pos.wrapping_add(3);
} else {
let Some(np) = json_obj_emit_last_slow(dst, pos, dlim, hv, qoffs, spec.k, qtot, ks, klen, data, fstart, flen, c_next) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
} else if flen <= 32 && pos <= dlim64 {
pos = json_arr_write_fast32(dst, pos, data, fstart, flen, col);
store_u32_le(dst, pos, 0x000a5d22);
pos = pos.wrapping_add(3);
} else {
let Some(np) = json_arr_emit_field_slow(dst, pos, dlim, data, fstart, flen, col, true) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
} else if !spec.is_obj && spec.emit_empty {
if dlim.wrapping_sub(pos) < 3 {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
}
store_u16_le(dst, pos, 0x5d5b);
dst[pos.wrapping_add(2) as usize] = 10;
pos = pos.wrapping_add(3);
}
rows = rows.wrapping_add(1);
row_start = stop.wrapping_add(1);
row_out_start = pos;
fstart = row_start;
col = 0;
}
}
base = base.wrapping_add(64);
}
}
while base < spec.end {
let b = data[base as usize];
if b == spec.delim {
let flen = base.wrapping_sub(fstart);
if spec.is_obj {
if col >= spec.k {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: true };
}
let ks = qoffs[col as usize];
let klen = qoffs[col.wrapping_add(1) as usize].wrapping_sub(ks);
let room = dlim.wrapping_sub(pos);
if klen > room || flen > room.wrapping_sub(klen) {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
}
pos = copy_into(dst, pos, hv, ks, klen);
if flen > 0 {
pos = copy_into(dst, pos, data, fstart, flen);
}
} else {
let Some(np) = json_arr_emit_field_slow(dst, pos, dlim, data, fstart, flen, col, false) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
col = col.wrapping_add(1);
fstart = base.wrapping_add(1);
} else if b == 10 {
let rstop = if spec.strip_cr && base > row_start && data[base.wrapping_sub(1) as usize] == 13 {
base.wrapping_sub(1)
} else {
base
};
if row_start < rstop {
let flen = rstop.wrapping_sub(fstart);
if spec.is_obj {
if col >= spec.k {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: true };
}
let ks = qoffs[col as usize];
let klen = qoffs[col.wrapping_add(1) as usize].wrapping_sub(ks);
let Some(np) = json_obj_emit_last_slow(dst, pos, dlim, hv, qoffs, spec.k, qtot, ks, klen, data, fstart, flen, col.wrapping_add(1)) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
} else {
let Some(np) = json_arr_emit_field_slow(dst, pos, dlim, data, fstart, flen, col, true) else {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
};
pos = np;
}
} else if !spec.is_obj && spec.emit_empty {
if dlim.wrapping_sub(pos) < 3 {
return JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false };
}
store_u16_le(dst, pos, 0x5d5b);
dst[pos.wrapping_add(2) as usize] = 10;
pos = pos.wrapping_add(3);
}
rows = rows.wrapping_add(1);
row_start = base.wrapping_add(1);
row_out_start = pos;
fstart = row_start;
col = 0;
}
base = base.wrapping_add(1);
}
JsonPlainStep { next: row_start, rows, pos: row_out_start, hit_extra: false }
}

/// Write a plain (quote-free, LF or CRLF-only) ASCII or pre-validated UTF-8 JSON object stream from `data[from..end]`
/// directly into `out`, using branchless 32-byte overlapping copies whenever `klen <= 32`,
/// `flen <= 32`, and 64 bytes of spare tail remain. Stops cleanly at a row boundary before
/// overflowing `out.b` or when a row exceeds `k` columns.
pub(crate) fn emit_json_plain_obj_into(data: &[u8], from: u64, end: u64, delim: u8, strip_cr: bool, hv: &[u8], qoffs: &[u64], k: u64, out: &mut Out) -> JsonPlainStep {
emit_json_plain_core(data, hv, qoffs, JsonPlainSpec { from, end, delim, strip_cr, k, is_obj: true, emit_empty: false }, out)
}

/// Write a plain (quote-free, LF or CRLF-only) ASCII or pre-validated UTF-8 JSON array stream (`to-json --no-headers`
/// when `emit_empty` is false, `dump` when `emit_empty` is true) directly into `out`.
pub(crate) fn emit_json_plain_arr_into(data: &[u8], from: u64, end: u64, delim: u8, strip_cr: bool, emit_empty: bool, out: &mut Out) -> JsonPlainStep {
let no_hv: [u8; 0] = [];
let no_q: [u64; 0] = [];
emit_json_plain_core(data, &no_hv, &no_q, JsonPlainSpec { from, end, delim, strip_cr, k: 0, is_obj: false, emit_empty }, out)
}

impl heme_csv_lib::PlainSink for JsonSink {
fn accepts(&self) -> bool {
!self.has_err && !self.jhdr.has_err && matches!(self.text, JsonText::Ascii)
}
#[inline]
fn next_column(&self) -> Option<u64> {
Some(self.col)
}
#[inline]
fn on_plain_field(&mut self, field: &[u8]) {
json_key(self);
wrap_quoted_raw(&mut self.out, field, 0, field.len() as u64, b'"');
self.col += 1;
}
#[inline]
fn on_plain_row(&mut self, _raw: &[u8], row: heme_csv_lib::Row) {
heme_csv_lib::FieldSink::on_row(self, row);
}
}

#[cold]
pub(crate) fn json_quoted_field_slow(s: &mut JsonSink, field: &[u8], span: heme_csv_lib::FieldSpan, need_quotes: bool) {
let q_step: u64 = if matches!(span.quoting, heme_csv_lib::Quoting::Escaped) {
2
} else {
1
};
let need_esc = matches!(span.quoting, heme_csv_lib::Quoting::Escaped) || (need_quotes && has_any(field, 10, 10, 10));
if s.col < s.jhdr.ncols || matches!(s.jhdr.shape, JsonShape::Array) {
if s.col < s.jhdr.ncols {
let ks = s.jhdr.qoffs[s.col as usize];
{ let len = s.jhdr.qoffs[s.col.wrapping_add(1) as usize].wrapping_sub(ks); s.out.append(&s.jhdr.qbuf, ks, len) };
} else if s.col == 0 {
s.out.push_u16_le(0x225b);
} else {
s.out.push_u16_le(0x2c22);
s.out.push_byte(34);
}
if need_esc {
s.cur_line = s.cur_line.wrapping_add(write_json_ascii_body(&mut s.out, field, q_step));
} else {
s.out.append(field, 0, field.len() as u64);
}
s.q_open = true;
} else {
if s.q_open {
s.out.push_byte(34);
s.q_open = false;
}
s.extra_n = { let next_num = s.extra_n; emit_extra_key(&mut s.out, &s.jhdr, next_num) };
if matches!(span.quoting, heme_csv_lib::Quoting::Escaped) || (need_quotes && has_any(field, 10, 10, 10)) {
json_quoted_ascii(s, field, span.quoting);
} else {
wrap_quoted_raw(&mut s.out, field, 0, field.len() as u64, 34);
}
}
}

#[cold]
pub(crate) fn json_quoted_row_slow(s: &mut JsonSink, row: heme_csv_lib::Row) {
let k: u64 = s.jhdr.ncols;
if s.q_open {
let tail_len: u64 = if s.col < k {
s.jhdr.qoffs[k as usize].wrapping_sub(s.jhdr.qoffs[s.col as usize])
} else {
0
};
let base: u64 = s.out.len;
s.out.ensure(tail_len.wrapping_add(3));
let dst = &mut s.out.b[base as usize..base.wrapping_add(tail_len).wrapping_add(3) as usize];
let mid: u64 = if tail_len > 0 {
copy_into(dst, 0, &s.jhdr.qbuf, s.jhdr.qoffs[s.col as usize], tail_len)
} else {
0
};
store_u16_le(dst, mid, 0x7d22);
dst[mid.wrapping_add(2) as usize] = 10;
s.out.len = base.wrapping_add(tail_len).wrapping_add(3);
s.q_open = false;
} else {
s.out.push_u16_le(0x0a7d);
}
s.col = 0;
s.extra_n = 1;
s.cur_line = row.line;
}

impl heme_csv_lib::QuotedSink for JsonSink {
fn accepts_quoted(&self) -> bool {
!self.has_err && !self.jhdr.has_err && matches!(self.text, JsonText::Ascii) && (matches!(self.jhdr.shape, JsonShape::Array) || self.jhdr.ncols > 0)
}
#[inline(always)]
fn next_quoted_col(&self) -> Option<u64> {
Some(self.col)
}
#[inline(always)]
fn on_quoted_field(&mut self, field: &[u8], span: heme_csv_lib::FieldSpan, need_quotes: bool) {
let c: u64 = self.col;
if c == 0 {
self.row_out_save = self.out.len;
self.row_line_start = self.cur_line;
}
let plain = !matches!(span.quoting, heme_csv_lib::Quoting::Escaped) && !(need_quotes && has_any(field, 10, 10, 10));
if plain && c < self.jhdr.ncols && self.jhdr.qoffs[c.wrapping_add(1) as usize].wrapping_sub(self.jhdr.qoffs[c as usize]) <= 32 {
let ks: u64 = self.jhdr.qoffs[c as usize];
let klen: u64 = self.jhdr.qoffs[c.wrapping_add(1) as usize].wrapping_sub(ks);
let flen: u64 = field.len() as u64;
let base: u64 = self.out.len;
self.out.ensure(klen.wrapping_add(flen).wrapping_add(32));
let dst = &mut self.out.b[base as usize..base.wrapping_add(klen).wrapping_add(flen).wrapping_add(32) as usize];
json_copy_wild32(dst, 0, &self.jhdr.qbuf, ks);
if flen > 0 {
let _ = copy_into(dst, klen, field, 0, flen);
}
self.out.len = base.wrapping_add(klen).wrapping_add(flen);
self.q_open = true;
} else if plain && matches!(self.jhdr.shape, JsonShape::Array) {
let flen: u64 = field.len() as u64;
let pfx: u64 = if c == 0 {
2
} else {
3
};
let base: u64 = self.out.len;
self.out.ensure(pfx.wrapping_add(flen).wrapping_add(1));
let dst = &mut self.out.b[base as usize..base.wrapping_add(pfx).wrapping_add(flen).wrapping_add(1) as usize];
if c == 0 {
store_u16_le(dst, 0, 0x225b);
} else {
store_u32_le(dst, 0, 0x00222c22);
}
if flen > 0 {
let _ = copy_into(dst, pfx, field, 0, flen);
}
self.out.len = base.wrapping_add(pfx).wrapping_add(flen);
self.q_open = true;
} else {
json_quoted_field_slow(self, field, span, need_quotes);
}
self.col = c.wrapping_add(1);
}
#[inline(always)]
fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: heme_csv_lib::Row) {
if row.fields == 0 {
if matches!(self.blank, BlankRow::Emit) {
self.out.push_str("[]\n");
}
self.cur_line = row.line;
return;
}
if self.q_open && (matches!(self.jhdr.shape, JsonShape::Array) || self.col == self.jhdr.ncols) {
let base: u64 = self.out.len;
self.out.ensure(3);
let dst = &mut self.out.b[base as usize..base.wrapping_add(3) as usize];
store_u16_le(dst, 0, if matches!(self.jhdr.shape, JsonShape::Array) {
0x5d22
} else {
0x7d22
});
dst[2] = 10;
self.out.len = base.wrapping_add(3);
self.q_open = false;
self.col = 0;
self.extra_n = 1;
self.cur_line = row.line;
return;
}
json_quoted_row_slow(self, row);
}
fn rollback_row(&mut self) {
if self.col > 0 {
self.out.len = self.row_out_save;
self.cur_line = self.row_line_start;
}
self.col = 0;
self.extra_n = 1;
self.q_open = false;
}
}
