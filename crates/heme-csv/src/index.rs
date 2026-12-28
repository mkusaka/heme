//! `apps/bcsv/index.blood`.
use crate::*;

pub const INDEX_DEFAULT_STRIDE: u64 = 256;

pub const INDEX_MAX_STRIDE: u64 = 1_000_000;

pub(crate) const INDEX_HDR_BYTES: u64 = 104;

pub(crate) const INDEX_CHECKSUM_BYTES: u64 = 8;

pub(crate) const INDEX_MIN_BYTES: u64 = INDEX_HDR_BYTES + INDEX_CHECKSUM_BYTES;

pub(crate) const INDEX_MAX_FILE_BYTES: u64 = 134_217_728;

pub(crate) const INDEX_MAX_CHECKPOINTS: u64 = (INDEX_MAX_FILE_BYTES - INDEX_MIN_BYTES) / 8;

pub(crate) const INDEX_HASH_SAMPLE: u64 = 4096;

pub(crate) const INDEX_VERSION: u8 = 4;

pub(crate) const IDX_FLAG_COMMENT: u8 = 1;

pub(crate) const IDX_FLAG_HEADERS: u8 = 2;

pub(crate) const IDX_FLAG_STRICT: u8 = 4;

pub(crate) const IDX_FLAG_BOM: u8 = 8;

#[derive(Debug)]
pub struct CsvIndex {
pub source_size: u64,
pub source_mtime_ns: u64,
pub source_ctime_ns: u64,
pub source_inode: u64,
pub stride: u64,
pub total_rows: u64,
pub first_row_cols: u64,
pub bom_bytes: u64,
pub data_start_offset: u64,
pub header_hash: u64,
pub max_field_bytes: u64,
pub offsets: Vec<u64>,
}

/// What an edit cannot hide from the index. `touch -r`, `cp -p` and `rsync -t` can restore
/// a file's mtime, but any write or rename moves its change time, and a copy gets a new inode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceStamp {
pub ctime_ns: u64,
pub inode: u64,
}

/// The stamp of host file `fd`, or `.None` when it can't be read. Windows reports the
/// creation time as `ctime`, which an in-place write never moves, so there is no stamp there
/// and `count`, `slice` and `stats` always stream instead of trusting an index.
pub(crate) fn source_stamp(fd: Fd) -> Option<SourceStamp> {
let st = match fd.fstat() { Ok(v) => v, Err(Errno { .. }) => return None, };
let c = rt::sys::stat_ctime(st);
let ctime_ns = if c.sec < 0 || c.nsec < 0 {
0u64
} else if c.sec as u64 >= 18_000_000_000 {
0xffff_ffff_ffff_ffff
} else {
c.sec as u64 * 1_000_000_000 + c.nsec as u64
};
Some(SourceStamp { ctime_ns, inode: rt::sys::stat_meta(st).inode })
}

pub(crate) fn index_checksum(data: &[u8]) -> u64 {
rt::hash::xxh64(data, 0)
}

/// Number of checkpoints stored for `total_rows` data rows at `stride` (`stride >= 1`).
pub(crate) fn index_checkpoints_for(total_rows: u64, stride: u64) -> u64 {
if total_rows == 0 {
0
} else {
(total_rows - 1) / stride + 1
}
}

/// Encoded `.idx` byte length for `checkpoints`, or `.None` when it exceeds `INDEX_MAX_CHECKPOINTS`.
pub(crate) fn index_encoded_bytes(checkpoints: u64) -> Option<u64> {
if checkpoints > INDEX_MAX_CHECKPOINTS {
return None;
}
Some(INDEX_MIN_BYTES + checkpoints * 8)
}

pub(crate) fn index_too_large(input_path: &str, stride: u64) -> Fault {
let msg = if stride < INDEX_MAX_STRIDE {
rt::text(&[&"index for ", &input_path, &" exceeds ", &INDEX_MAX_FILE_BYTES, &" bytes (", &INDEX_MAX_CHECKPOINTS, &" checkpoints) at --stride ", &stride, &"; increase --stride (up to ", &INDEX_MAX_STRIDE, &")"])
} else {
rt::text(&[&"index for ", &input_path, &" exceeds ", &INDEX_MAX_FILE_BYTES, &" bytes (", &INDEX_MAX_CHECKPOINTS, &" checkpoints) even at maximum --stride ", &INDEX_MAX_STRIDE])
};
Fault::Usage(msg)
}

pub(crate) fn check_index_checkpoints(checkpoints: u64, input_path: &str, stride: u64) -> Result<(), Fault> {
if checkpoints > INDEX_MAX_CHECKPOINTS {
return Err(index_too_large(input_path, stride));
};
Ok(())
}

pub(crate) fn index_flags_of(o: &Opts) -> u8 {
let mut f: u8 = 0;
if matches!(o.comment, Some(_)) {
f = f | IDX_FLAG_COMMENT;
}
if o.headers {
f = f | IDX_FLAG_HEADERS;
}
if o.strict {
f = f | IDX_FLAG_STRICT;
}
if o.bom {
f = f | IDX_FLAG_BOM;
}
f
}

pub(crate) fn index_comment_byte_of(o: &Opts) -> u8 {
match o.comment {
Some(c) => c,
None => 0,
}
}

pub fn default_index_path_os(input_os: &OsPath) -> OsPath {
let raw = input_os.view_of();
let mut b = Bytes::with_capacity(raw.len() + 4);
rt::push_bytes(&mut b, raw);
rt::push_bytes(&mut b, ".idx".as_bytes());
rt::OsPath::from_bytes(&b)
}

pub(crate) fn index_header_hash(fd: Fd, file_len: u64) -> Option<u64> {
let want = if file_len < INDEX_HASH_SAMPLE {
file_len
} else {
INDEX_HASH_SAMPLE
};
let mut sample = Bytes::with_capacity(want as usize);
if want > 0 {
let got = match rt::sys::fs::read_at(fd, 0, want, &mut sample) { Ok(v) => v, Err(_) => return None };
if got != want {
return None;
}
}
Some(rt::hash::fnv1a(&sample))
}

pub(crate) fn encode_index(idx: &CsvIndex, o: &Opts) -> Option<Vec<u8>> {
let n = idx.offsets.len() as u64;
let total_bytes = match index_encoded_bytes(n) { Some(v) => v, None => return None };
let body_len = total_bytes - INDEX_CHECKSUM_BYTES;
let mut b = vec![0; total_bytes as usize];
// Magic: "BCSVX1\0\0"
b[0] = b'B';
b[1] = b'C';
b[2] = b'S';
b[3] = b'V';
b[4] = b'X';
b[5] = b'1';
b[6] = 0;
b[7] = 0;
b[8] = INDEX_VERSION;
b[9] = o.delim;
b[10] = o.quote;
b[11] = index_comment_byte_of(o);
b[12] = index_flags_of(o);
store_u64_le(&mut b, 16, idx.source_size);
store_u64_le(&mut b, 24, idx.source_mtime_ns);
store_u64_le(&mut b, 32, idx.stride);
store_u64_le(&mut b, 40, idx.total_rows);
store_u64_le(&mut b, 48, idx.first_row_cols);
store_u64_le(&mut b, 56, idx.bom_bytes);
store_u64_le(&mut b, 64, idx.data_start_offset);
store_u64_le(&mut b, 72, idx.header_hash);
store_u64_le(&mut b, 80, idx.max_field_bytes);
store_u64_le(&mut b, 88, idx.source_ctime_ns);
store_u64_le(&mut b, 96, idx.source_inode);
for i in 0..n {
store_u64_le(&mut b, INDEX_HDR_BYTES + i * 8, idx.offsets[i as usize]);
}
let checksum = index_checksum(&b[..body_len as usize]);
store_u64_le(&mut b, body_len, checksum);
Some(b)
}

/// Decode and strictly validate `raw` against `o`, `meta`, and `hdr_hash`. Returns `.None` on any
/// staleness, dialect mismatch, truncation, or structural corruption (fail-closed).
pub fn decode_index_checked(raw: &[u8], o: &Opts, source_size: u64, source_mtime_ns: u64, stamp: SourceStamp, hdr_hash: u64) -> Option<CsvIndex> {
if (raw.len() as u64) < INDEX_MIN_BYTES {
return None;
}
if raw[0] != b'B' || raw[1] != b'C' || raw[2] != b'S' || raw[3] != b'V' || raw[4] != b'X' || raw[5] != b'1' || raw[6] != 0 || raw[7] != 0 {
return None;
}
if raw[8] != INDEX_VERSION {
return None;
}
if raw[9] != o.delim || raw[10] != o.quote || raw[11] != index_comment_byte_of(o) || raw[12] != index_flags_of(o) {
return None;
}
if raw[13] != 0 || raw[14] != 0 || raw[15] != 0 {
return None;
}
let idx_size = load_u64_le(raw, 16);
let idx_mtime = load_u64_le(raw, 24);
let stride = load_u64_le(raw, 32);
let total_rows = load_u64_le(raw, 40);
let first_row_cols = load_u64_le(raw, 48);
let bom_bytes = load_u64_le(raw, 56);
let data_start_offset = load_u64_le(raw, 64);
let idx_hash = load_u64_le(raw, 72);
let idx_max_field_bytes = load_u64_le(raw, 80);
let idx_ctime = load_u64_le(raw, 88);
let idx_inode = load_u64_le(raw, 96);
if idx_size != source_size || idx_mtime != source_mtime_ns || idx_hash != hdr_hash {
return None;
}
if idx_ctime != stamp.ctime_ns || idx_inode != stamp.inode {
return None;
}
if idx_max_field_bytes == 0 || idx_max_field_bytes > o.max_field_bytes {
return None;
}
if stride == 0 || stride > INDEX_MAX_STRIDE {
return None;
}
if bom_bytes != 0 && bom_bytes != 3 {
return None;
}
if bom_bytes > data_start_offset || data_start_offset > source_size {
return None;
}
let expected_ckpts = index_checkpoints_for(total_rows, stride);
let total_bytes = match index_encoded_bytes(expected_ckpts) { Some(v) => v, None => return None };
if raw.len() as u64 != total_bytes {
return None;
}
let body_len = total_bytes - INDEX_CHECKSUM_BYTES;
if load_u64_le(raw, body_len) != index_checksum(&raw[..body_len as usize]) {
return None;
}
let mut offsets: Vec<u64> = Vec::with_capacity(expected_ckpts as usize);
let mut prev: u64 = 0;
for i in 0..expected_ckpts {
let off = load_u64_le(raw, INDEX_HDR_BYTES + i * 8);
if off >= source_size || off < data_start_offset {
return None;
}
if i == 0 && off != data_start_offset {
return None;
}
if i > 0 && off <= prev {
return None;
}
prev = off;
offsets.push(off);
}
Some(CsvIndex { source_size: idx_size, source_mtime_ns: idx_mtime, source_ctime_ns: idx_ctime, source_inode: idx_inode, stride, total_rows, first_row_cols, bom_bytes, data_start_offset, header_hash: idx_hash, max_field_bytes: idx_max_field_bytes, offsets })
}

/// Probe and load the sidecar `.idx` for `fd`/`o`, returning `.None` if absent, non-regular,
/// oversized, stale, or corrupt.
pub(crate) fn try_load_sidecar_index(fd: Fd, o: &Opts, stamp: SourceStamp) -> Option<CsvIndex> {
let Input::File(input_os) = &o.input else {
return None;
};
let meta = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return None };
if !matches!(meta.kind, FileKind::File) {
return None;
}
let idx_os = default_index_path_os(input_os);
let idx_st = match rt::sys::fs::stat_os(&idx_os) { Ok(v) => v, Err(_) => return None };
if !matches!(idx_st.kind, FileKind::File) || idx_st.len < INDEX_MIN_BYTES || idx_st.len > INDEX_MAX_FILE_BYTES {
return None;
}
let idx_fd = match rt::sys::fs::open_os(&idx_os, OpenHow::Read) { Ok(v) => v, Err(_) => return None };
let end_3__ = 'defer_3: {
let fmeta = match rt::sys::fs::stat_fd(idx_fd) { Ok(v) => v, Err(_) => break 'defer_3 None };
if !matches!(fmeta.kind, FileKind::File) || fmeta.len < INDEX_MIN_BYTES || fmeta.len > INDEX_MAX_FILE_BYTES {
break 'defer_3 None;
}
let mut raw = Bytes::with_capacity(fmeta.len as usize);
loop {
let n = match rt::sys::fs::read_some(idx_fd, &mut raw) { Ok(v) => v, Err(_) => break 'defer_3 None };
if n == 0 {
break;
}
if raw.len() as u64 > INDEX_MAX_FILE_BYTES {
break 'defer_3 None;
}
}
// A change in the same clock tick as the index write can leave every stamp equal, so only
// trust an index written after the source last changed (git's "racily clean" rule).
if stamp.ctime_ns >= fmeta.modified.ns as u64 {
break 'defer_3 None;
}
let hdr_hash = match index_header_hash(fd, meta.len) { Some(v) => v, None => break 'defer_3 None };
decode_index_checked(&raw, o, meta.len, meta.modified.ns as u64, stamp, hdr_hash)
};
let _ = match 'try_5: {
match rt::sys::fs::close(idx_fd) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_3__
}

/// O(1) indexed `bcsv count`: returns `true` when answered from a fresh sidecar index.
pub(crate) fn try_indexed_count(fd: Fd, o: &Opts) -> Result<bool, IoError> {
let stamp = match file_jobs::stamp(fd) { Some(v) => v, None => return Ok(false) };
let Some(idx) = try_load_sidecar_index(fd, o, stamp) else {
return Ok(false);
};
let mut out = Out::new();
out.push_u64(idx.total_rows);
out.push_byte(9);
out.push_u64(idx.first_row_cols);
out.push_byte(10);
out.flush()?;
Ok(true)
}

/// O(stride + len) indexed `bcsv slice`: emits header, seeks directly to `offsets[start / stride]`,
/// skips `start % stride` rows, and emits `len` rows without scanning the rest of the file.
pub(crate) fn try_indexed_slice(fd: Fd, o: &Opts) -> Result<bool, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let stamp = match file_jobs::stamp(fd) { Some(v) => v, None => return Ok(false) };
let Some(idx) = try_load_sidecar_index(fd, o, stamp) else {
return Ok(false);
};
let opts = opts_of(o);
let mut out = record_out(o.comment);
// 1. Emit the header row if `--headers` is active and a header exists.
if o.headers && idx.data_start_offset > idx.bom_bytes {
let hdr_len = idx.data_start_offset - idx.bom_bytes;
let buf_cap = if hdr_len < IN_CHUNK {
hdr_len
} else {
IN_CHUNK
};
let rdr_cap = if hdr_len < 4096 {
hdr_len
} else {
4096
};
let mut hdr_buf = Bytes::with_capacity(buf_cap as usize);
let mut rdr = heme_csv_lib::StreamReader::with_capacity(opts, rdr_cap);
let mut hdr_pos = idx.bom_bytes;
let mut hdr_spans = Vec::new();
loop {
let prev_pos = hdr_pos;
feed_index_chunk(fd, idx.data_start_offset, &mut hdr_pos, &mut hdr_buf, &mut rdr).map_err(rt::OneOf5::D)?;
if prev_pos < idx.data_start_offset && hdr_pos == prev_pos {
return Ok(false);
}
if let Some(marker) = o.comment {
if !rdr.skip_comments(marker) {
continue;
}
}
match rdr.next_row(&mut hdr_spans).map_err(rt::OneOf5::B)? {
heme_csv_lib::StreamStep::NeedMore => continue,
heme_csv_lib::StreamStep::Eof => break,
heme_csv_lib::StreamStep::Row(..) => {
write_row_for(&mut out, rdr.buffer(), &hdr_spans, opts, opts);
out.check().map_err(rt::OneOf5::D)?;
break;
},
}
}
}
// 2. Empty window or start past EOF: flush header and finish immediately.
let start = o.start.unwrap_or(0);
let zero_len = match o.len {
Some(n) => n == 0,
None => false,
};
if zero_len || start >= idx.total_rows {
out.flush().map_err(rt::OneOf5::D)?;
return Ok(true);
}
// 3. Jump directly to checkpoint `k = start / idx.stride` and stream only the needed window.
let ckpt_idx = start / idx.stride;
if ckpt_idx >= idx.offsets.len() as u64 {
return Ok(false);
}
let seek_pos = idx.offsets[ckpt_idx as usize];
let skip_in_ckpt = start - ckpt_idx * idx.stride;
let avail = idx.total_rows - start;
let want_rows = match o.len {
Some(n) if n < avail => n,
_ => avail,
};
let mut slc = slice_sink(opts, skip_in_ckpt, Some(want_rows), out);
let mut reader = heme_csv_lib::StreamReader::with_capacity(opts, 4096);
let mut chunk = Bytes::with_capacity(IN_CHUNK as usize);
let mut pos = seek_pos;
let target_end = skip_in_ckpt + want_rows;
while pos < idx.source_size && slc.rows < target_end {
let left = idx.source_size - pos;
let room = IN_CHUNK - chunk.len() as u64;
let take = if left < room {
left
} else {
room
};
let n = rt::sys::fs::read_at(fd, pos, take, &mut chunk).map_err(rt::OneOf5::D)?;
if n == 0 {
break;
}
pos += n;
let at_eof = pos >= idx.source_size;
let end = if at_eof || matches!(o.comment, Some(_)) {
chunk.len() as u64
} else {
heme_csv_lib::chunk_cut(&chunk)
};
let data = &chunk[..end as usize];
if let Some(marker) = o.comment {
reader.feed(data);
loop {
if slc.rows >= target_end {
break;
}
if !reader.skip_comments(marker) {
break;
}
match reader.scan_row(&mut slc).map_err(rt::OneOf5::B)? {
heme_csv_lib::StreamStep::Row(..) => slc.out.check().map_err(rt::OneOf5::D)?,
heme_csv_lib::StreamStep::NeedMore | heme_csv_lib::StreamStep::Eof => break,
}
}
} else {
let mut tail_from: u64 = 0;
let pend = if reader.buffered_bytes() == 0 {
plain_chunk_end(data, opts)
} else {
0
};
if pend > 0 {
let ps = scan_plain_kind(data, pend, opts.quote);
if ps.kind != 0 {
feed_slice_plain(&mut slc, data, pend, ps.kind, ps.rows).map_err(rt::OneOf5::D)?;
tail_from = pend;
}
}
if tail_from < data.len() as u64 && slc.rows < target_end {
let _ = reader.feed_projected(&data[tail_from as usize..data.len()], &mut slc).map_err(rt::OneOf5::B)?;
slc.out.check().map_err(rt::OneOf5::D)?;
}
}
chunk.drain(..end as usize);
}
if slc.rows < target_end {
reader.finish();
if let Some(marker) = o.comment {
loop {
if slc.rows >= target_end {
break;
}
if !reader.skip_comments(marker) {
break;
}
match reader.scan_row(&mut slc).map_err(rt::OneOf5::B)? {
heme_csv_lib::StreamStep::Row(..) => slc.out.check().map_err(rt::OneOf5::D)?,
heme_csv_lib::StreamStep::NeedMore | heme_csv_lib::StreamStep::Eof => break,
}
}
} else {
let _ = reader.drain_sink(&mut slc).map_err(rt::OneOf5::B)?;
}
}
slc.out.flush().map_err(rt::OneOf5::D)?;
Ok(true)
}

/// Derive exact row-boundary stripes from a fresh sidecar index for parallel `stats --jobs N`.
pub(crate) fn try_indexed_stripes(fd: Fd, o: &Opts, start: u64, end_eof: u64, jobs: u64) -> Option<Vec<Stripe>> {
let stamp = match source_stamp(fd) { Some(v) => v, None => return None };
let idx = match try_load_sidecar_index(fd, o, stamp) { Some(v) => v, None => return None };
let nck = idx.offsets.len() as u64;
if nck < jobs || idx.data_start_offset > start {
return None;
}
// SAFETY: `Stripe` has only numbers and `bool`s, and all of them are zero.
let mut slots = unsafe { rt::zeroed(Stripe { start: 0, end: 0 }, jobs as usize) };
let mut prev = start;
for i in 0..jobs {
let seg_end = if i + 1 < jobs {
let ci = ((i + 1) * nck) / jobs;
let off = idx.offsets[ci as usize];
if off <= prev || off >= end_eof {
return None;
}
off
} else {
end_eof
};
slots[i as usize] = Stripe { start: prev, end: seg_end };
prev = seg_end;
}
Some(slots)
}

/// Index one stripe in parallel using `csv.index_rows_prefix` once its exact `row_base` is known.
pub(crate) fn index_carry_tail(carry: &Bytes, end_off: u64, line: u64, opts: heme_csv_lib::Options, stride: u64, row_base: u64, out: &mut Vec<u64>) -> Result<heme_csv_lib::CountResult, heme_csv_lib::Error> {
let c_abs = end_off - carry.len() as u64;
Ok(heme_csv_lib::index_rows_prefix(carry, 0, line, opts, true, stride, row_base, c_abs, out).map_err(|e| e.shifted(c_abs))?)
}

pub(crate) fn index_chunk_step(buf: &mut Bytes, carry: &mut Bytes, abs_buf: u64, line: &mut u64, opts: heme_csv_lib::Options, is_end: bool, eof_here: bool, stride: u64, row_base: u64, out: &mut Vec<u64>) -> Result<u64, heme_csv_lib::Error> {
if !carry.is_empty() {
let c_abs = abs_buf - carry.len() as u64;
rt::push_bytes(carry, buf);
buf.clear();
let res = heme_csv_lib::index_rows_prefix(carry, 0, *line, opts, eof_here, stride, row_base, c_abs, out).map_err(|e| e.shifted(c_abs))?;
*line = res.line;
carry.drain(..res.consumed as usize);
Ok(res.rows)
} else {
let cut = if is_end {
buf.len() as u64
} else {
heme_csv_lib::chunk_cut(buf)
};
let res = heme_csv_lib::index_rows_prefix(&buf[..cut as usize], 0, *line, opts, eof_here, stride, row_base, abs_buf, out).map_err(|e| e.shifted(abs_buf))?;
*line = res.line;
if res.consumed < buf.len() as u64 {
rt::push_bytes(carry, &buf[res.consumed as usize..]);
}
buf.clear();
Ok(res.rows)
}
}

pub(crate) fn index_stripe_range(raw: i32, stripe: Stripe, len: u64, opts: heme_csv_lib::Options, stride: u64, row_base: u64) -> Option<Vec<u64>> {
let mut out: Vec<u64> = Vec::new();
let mut buf = Bytes::with_capacity(IN_CHUNK as usize);
let mut carry = Bytes::new();
let mut at = stripe.start;
let mut rows_done: u64 = 0;
let mut line: u64 = 1;
while at < stripe.end {
let left = stripe.end - at;
let room = IN_CHUNK - buf.len() as u64;
let n = if left < room {
left
} else {
room
};
let prev_len = buf.len() as u64;
let got = match rt::bytes::bytes_::read_at(&mut buf, raw, at, n) { Ok(v) => v, Err(_) => return None };
if got != n {
return None;
}
let abs_buf = at - prev_len;
at += n;
let is_end = at == stripe.end;
let eof_here = is_end && stripe.end == len;
rows_done += match index_chunk_step(&mut buf, &mut carry, abs_buf, &mut line, opts, is_end, eof_here, stride, row_base + rows_done, &mut out) { Ok(v) => v, Err(_) => return None };
}
if !carry.is_empty() {
if stripe.end != len {
return None;
}
let res = match index_carry_tail(&carry, stripe.end, line, opts, stride, row_base + rows_done, &mut out) { Ok(v) => v, Err(_) => return None };
if res.consumed != carry.len() as u64 {
return None;
}
}
Some(out)
}

pub(crate) fn index_stripes_pass1(raw: i32, stripes: &[Stripe], len: u64, opts: heme_csv_lib::Options, counts: &mut Vec<u64>) -> bool {
let parts = rt::tasks::par_map(stripes, |&s| reduce_stripe(raw, s, len, opts, Cmd::Count, 0));
for &part in parts.iter() {
let Some(value) = part else {
return false;
};
counts.push(value.rows);
}
true
}

pub(crate) fn index_stripes_pass2(raw: i32, stripes: &[Stripe], bases: &[u64], len: u64, opts: heme_csv_lib::Options, stride: u64, all_offsets: &mut Vec<u64>) -> bool {
let mut ks: Vec<u64> = Vec::with_capacity(stripes.len());
for k in 0..stripes.len() as u64 {
ks.push(k);
}
let parts = rt::tasks::par_map(&ks, |&k| index_stripe_range(raw, stripes[k as usize], len, opts, stride, bases[k as usize]));
for part in parts {
let Some(offs) = &part else {
return false;
};
for &o_off in offs.iter() {
all_offsets.push(o_off);
}
}
true
}

/// Outcome of the parallel 2-pass index builder.
#[derive(Clone, Copy, Debug)]
pub enum ParallelIndex {
Fallback,
TooLarge,
Done(u64),
}

/// Parallel 2-pass SIMD index builder producing byte-identical checkpoints to serial `index`.
pub(crate) fn build_index_parallel(fd: Fd, opts: heme_csv_lib::Options, data_start: u64, cols_count: u64, jobs: u64, stride: u64, offsets: &mut Vec<u64>) -> ParallelIndex {
let meta = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return ParallelIndex::Fallback };
if !matches!(meta.kind, FileKind::File) || meta.len <= data_start || meta.len - data_start < jobs * MIN_PARALLEL_STRIPE {
return ParallelIndex::Fallback;
}
let slots = match sample_stripes(fd, data_start, meta.len, jobs, opts, cols_count) { Some(v) => v, None => return ParallelIndex::Fallback };
let raw = fd.raw;
let mut counts: Vec<u64> = Vec::with_capacity(jobs as usize);
if !index_stripes_pass1(raw, &slots, meta.len, opts, &mut counts) {
return ParallelIndex::Fallback;
}
let mut bases: Vec<u64> = Vec::with_capacity(jobs as usize);
let mut total: u64 = 0;
for i in 0..jobs {
bases.push(total);
total += counts[i as usize];
}
let ckpts = index_checkpoints_for(total, stride);
if ckpts > INDEX_MAX_CHECKPOINTS {
let after = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return ParallelIndex::Fallback };
if after != meta {
return ParallelIndex::Fallback;
}
return ParallelIndex::TooLarge;
}
let mut local_offs: Vec<u64> = Vec::with_capacity(ckpts as usize);
if !index_stripes_pass2(raw, &slots, &bases, meta.len, opts, stride, &mut local_offs) {
return ParallelIndex::Fallback;
}
let after = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return ParallelIndex::Fallback };
if after != meta {
return ParallelIndex::Fallback;
}
for &o_off in local_offs.iter() {
offsets.push(o_off);
}
ParallelIndex::Done(total)
}

/// Read up to one `IN_CHUNK` slice from `fd` into `reader`, marking EOF when exhausted.
pub(crate) fn feed_index_chunk(fd: Fd, meta_len: u64, file_pos: &mut u64, chunk: &mut Bytes, reader: &mut heme_csv_lib::StreamReader) -> Result<(), IoError> {
if *file_pos < meta_len {
let left = meta_len - *file_pos;
let take = if left < IN_CHUNK {
left
} else {
IN_CHUNK
};
chunk.clear();
let n = rt::sys::fs::read_at(fd, *file_pos, take, chunk)?;
if n == 0 {
reader.finish();
Ok(())
} else {
*file_pos += n;
reader.feed(chunk);
if *file_pos >= meta_len {
reader.finish();
};
Ok(())
}
} else {
reader.finish();
Ok(())
}
}

/// Fail with `Fault.Usage` when two file identities match or when either is unavailable (`.None`),
/// so an existing output is never treated as distinct on filesystems without `FileId` support.
pub(crate) fn require_distinct_file_id(a: Option<FileId>, b: Option<FileId>, input_path: &str, out_display: &str) -> Result<(), Fault> {
match (a, b) {
(Some(x), Some(y)) => { if x == y {
return Err(Fault::Usage(rt::text(&[&"index output '", &out_display, &"' must not be the same file as input '", &input_path, &"'"])));
}; Ok(()) },
_ => Err(Fault::Usage(rt::text(&[&"cannot verify index output '", &out_display, &"' is distinct from input '", &input_path, &"' (file identity unavailable)"]))),
}
}

/// Refuse an index output path that names or aliases the input CSV (exact path bytes, alternate
/// spelling such as `./data.csv`, hard link, or symlink to/from the input) so `Fs.write_os` does not
/// replace the source file or its input symlink. Fails closed when a required `Stat.file_id()` is
/// unavailable on an existing output (for example volumes without `FileIdInfo` or zero-inode `Fs`
/// layers), while keeping missing outputs, directories (rejected by `Fs.write_os`), and distinct
/// `.NotFound`-dangling symlinks allowed. Best-effort against concurrent directory mutations
/// between this check and `Fs.write_os`'s atomic rename.
pub(crate) fn reject_index_output_alias(input_os: &OsPath, input_path: &str, input_meta: Stat, out_os: &OsPath, out_display: &str) -> Result<(), rt::OneOf2<Fault, IoError>> {
if rt::bytes::eq(out_os.view_of(), input_os.view_of()) {
return Err(rt::OneOf2::A(Fault::Usage(rt::text(&[&"index output '", &out_display, &"' must not be the same file as input '", &input_path, &"'"]))));
}
let out_st: Stat = match rt::sys::fs::stat_os(out_os) { Ok(v) => v, Err(e) => {
if matches!(e.kind, IoKind::NotFound) {
return Ok(());
}
return Err(rt::OneOf2::B(e.with_path(out_display)));
}, };
if matches!(out_st.kind, FileKind::Dir) {
return Ok(());
}
// Re-stat `input_os` on each check rather than caching an unopened symlink's `FileId`, so
// inode reuse after unlink does not cause a stale match and a file recreated at `input_os` is
// still caught.
let input_entry: Option<Stat> = match 'try_18: {
Ok(Some(match rt::sys::fs::stat_os(input_os) { Ok(v) => v, Err(e) => break 'try_18 Err(e) }))
} { Ok(v) => v, Err(e) => if matches!(e.kind, IoKind::NotFound) {
None
} else {
return Err(rt::OneOf2::B(e.with_path(input_path)));
}, };
let input_id = input_meta.file_id();
if matches!(out_st.kind, FileKind::Symlink) {
if let Some(in_st) = input_entry && matches!(in_st.kind, FileKind::Symlink) {
require_distinct_file_id(in_st.file_id(), out_st.file_id(), input_path, out_display).map_err(rt::OneOf2::A)?;
}
let target_st: Option<Stat> = match 'try_19: {
Ok(Some(match rt::sys::fs::stat_follow_os(out_os) { Ok(v) => v, Err(e) => break 'try_19 Err(e) }))
} { Ok(v) => v, Err(e) => {
// A `.NotFound` dangling symlink cannot point at the opened regular input file, and
// `Fs.write_os` replaces the symlink entry itself via atomic rename.
if matches!(e.kind, IoKind::NotFound) {
None
} else {
return Err(rt::OneOf2::B(e.with_path(out_display)));
}
}, };
if let Some(ts) = target_st && !matches!(ts.kind, FileKind::Dir) {
require_distinct_file_id(input_id, ts.file_id(), input_path, out_display).map_err(rt::OneOf2::A)?;
if let Some(in_st) = input_entry && !matches!(in_st.kind, FileKind::Symlink | FileKind::Dir) {
require_distinct_file_id(in_st.file_id(), ts.file_id(), input_path, out_display).map_err(rt::OneOf2::A)?;
}
}
return Ok(());
}
require_distinct_file_id(input_id, out_st.file_id(), input_path, out_display).map_err(rt::OneOf2::A)?;
if let Some(in_st) = input_entry && !matches!(in_st.kind, FileKind::Symlink | FileKind::Dir) {
require_distinct_file_id(in_st.file_id(), out_st.file_id(), input_path, out_display).map_err(rt::OneOf2::A)?;
};
Ok(())
}

/// Build and atomically write a self-verifying `.idx` sidecar for `input_os`.
pub(crate) fn run_index_file(o: Opts, input_os: &OsPath) -> Result<u8, rt::OneOf3<heme_csv_lib::Error, Fault, IoError>> {
let input_path = input_os.display_safe();
let fd: Fd = rt::sys::fs::open_os(input_os, OpenHow::Read).map_err(|e| rt::OneOf3::C(e.with_path(&input_path)))?;
let end_20__ = 'defer_20: {
let meta = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e.with_path(&input_path))), };
if !matches!(meta.kind, FileKind::File) {
break 'defer_20 Err(rt::OneOf3::B(Fault::Usage(rt::text(&[&"'index' requires a regular file: ", &input_path]))));
}
let out_os: OsPath = match &o.index_out {
Some(p) => p.clone(),
None => default_index_path_os(input_os),
};
let out_display = out_os.display_safe();
match reject_index_output_alias(input_os, &input_path, meta, &out_os, &out_display) { Ok(v) => v, Err(e) => break 'defer_20 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
// Without a host descriptor the stamp is unknown; zeros never match a real file, so the
// index is written but never trusted.
let stamp = file_jobs::stamp(fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
let hdr_hash = match index_header_hash(fd, meta.len) { Some(v) => v, None => break 'defer_20 Err(rt::OneOf3::B(Fault::Usage(rt::text(&[&"failed to read header sample of ", &input_path])))) };
let opts = opts_of(&o);
let stride = o.index_stride.unwrap_or(INDEX_DEFAULT_STRIDE);
// Read BOM + first row to determine bom_bytes, first_row_cols, and data_start_offset.
let mut bom_bytes: u64 = 0;
let mut first_row_cols: u64 = 0;
let mut data_start: u64 = 0;
let mut start_line: u64 = 1;
let mut reader = heme_csv_lib::StreamReader::with_capacity(opts, 4096);
let mut chunk = Bytes::with_capacity(IN_CHUNK as usize);
let mut file_pos: u64 = 0;
if meta.len > 0 {
let mut bom_probe = Bytes::with_capacity(3);
let probe_len = if meta.len < 3 {
meta.len
} else {
3
};
let _ = match rt::sys::fs::read_at(fd, 0, probe_len, &mut bom_probe) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e)) };
bom_bytes = bom_start(&o, &bom_probe);
file_pos = bom_bytes;
data_start = bom_bytes;
// Scan until we observe the first row (or EOF).
let mut got_first = false;
while !got_first {
match feed_index_chunk(fd, meta.len, &mut file_pos, &mut chunk, &mut reader) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e)) };
if let Some(marker) = o.comment {
if !reader.skip_comments(marker) {
continue;
}
}
let row_off = bom_bytes + reader.consumed_bytes();
let row_ln = reader.line();
let mut noop = heme_csv_lib::NoopSink {  };
let step = match reader.scan_row(&mut noop) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::A(e.shifted(bom_bytes))), };
match step {
heme_csv_lib::StreamStep::NeedMore => continue,
heme_csv_lib::StreamStep::Eof => {
data_start = bom_bytes + reader.consumed_bytes();
start_line = reader.line();
first_row_cols = 0;
got_first = true;
},
heme_csv_lib::StreamStep::Row(r) => {
first_row_cols = r.fields;
if o.headers {
if let Some(marker) = o.comment {
// Advance past post-header comments so data_start matches offsets[0] (or EOF).
while !reader.skip_comments(marker) {
match feed_index_chunk(fd, meta.len, &mut file_pos, &mut chunk, &mut reader) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e)) };
}
}
data_start = bom_bytes + reader.consumed_bytes();
start_line = reader.line();
} else {
data_start = row_off;
start_line = row_ln;
}
got_first = true;
},
}
}
}
let mut offsets: Vec<u64> = Vec::new();
let mut total_rows: u64 = 0;
let mut used_parallel = false;
if o.jobs > 1 && matches!(o.comment, None) && data_start < meta.len {
match file_jobs::index_parallel(fd, opts, data_start, first_row_cols, o.jobs, stride, &mut offsets) {
ParallelIndex::Done(rows) => {
total_rows = rows;
used_parallel = true;
},
ParallelIndex::TooLarge => break 'defer_20 Err(rt::OneOf3::B(index_too_large(&input_path, stride))),
ParallelIndex::Fallback => {},
}
}
if !used_parallel && data_start < meta.len {
if let Some(marker) = o.comment {
let mut crdr = heme_csv_lib::StreamReader::with_capacity(opts, 4096);
let mut cpos = data_start;
let line_off = if start_line >= 1 {
start_line - 1
} else {
0
};
let mut noop = heme_csv_lib::NoopSink {  };
let mut rbuf = Bytes::with_capacity(IN_CHUNK as usize);
loop {
if cpos < meta.len {
let left = meta.len - cpos;
let take = if left < IN_CHUNK {
left
} else {
IN_CHUNK
};
rbuf.clear();
let n = match rt::sys::fs::read_at(fd, cpos, take, &mut rbuf) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e)) };
if n == 0 {
crdr.finish();
} else {
cpos += n;
crdr.feed(&rbuf);
}
} else {
crdr.finish();
}
loop {
if !crdr.skip_comments(marker) {
break;
}
let row_abs = data_start + crdr.consumed_bytes();
let step = match crdr.scan_row(&mut noop) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::A(shift_csv_err(e, line_off, data_start))), };
match step {
heme_csv_lib::StreamStep::Row(..) => {
if total_rows % stride == 0 {
match check_index_checkpoints(offsets.len() as u64 + 1, &input_path, stride) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::B(e)) };
offsets.push(row_abs);
}
total_rows += 1;
},
heme_csv_lib::StreamStep::NeedMore | heme_csv_lib::StreamStep::Eof => break,
}
}
if crdr.is_finished() {
break;
}
}
} else {
let mut buf = Bytes::with_capacity(IN_CHUNK as usize);
let mut carry = Bytes::new();
let mut at = data_start;
let mut cur_line = start_line;
while at < meta.len {
let left = meta.len - at;
let room = IN_CHUNK - buf.len() as u64;
let n = if left < room {
left
} else {
room
};
let prev_len = buf.len() as u64;
let got = match rt::sys::fs::read_at(fd, at, n, &mut buf) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e)) };
if got == 0 {
break;
}
let abs_buf = at - prev_len;
at += got;
let eof_here = at >= meta.len;
total_rows += match index_chunk_step(&mut buf, &mut carry, abs_buf, &mut cur_line, opts, eof_here, eof_here, stride, total_rows, &mut offsets) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::A(e)) };
match check_index_checkpoints(offsets.len() as u64, &input_path, stride) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::B(e)) };
}
if !carry.is_empty() {
let res = match index_carry_tail(&carry, meta.len, cur_line, opts, stride, total_rows, &mut offsets) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::A(e)) };
total_rows += res.rows;
}
}
}
let after = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::C(e.with_path(&input_path))), };
let after_stamp = file_jobs::stamp(fd).unwrap_or_else(|| SourceStamp { ctime_ns: 0, inode: 0 });
if after.len != meta.len || after.modified.ns != meta.modified.ns || after_stamp != stamp {
break 'defer_20 Err(rt::OneOf3::B(Fault::Usage(rt::text(&[&input_path, &" changed while it was being indexed; run hcsv index again"]))));
}
match check_index_checkpoints(index_checkpoints_for(total_rows, stride), &input_path, stride) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::B(e)) };
match check_index_checkpoints(offsets.len() as u64, &input_path, stride) { Ok(v) => v, Err(e) => break 'defer_20 Err(rt::OneOf3::B(e)) };
let idx = CsvIndex { source_size: meta.len, source_mtime_ns: meta.modified.ns as u64, source_ctime_ns: stamp.ctime_ns, source_inode: stamp.inode, stride, total_rows, first_row_cols, bom_bytes, data_start_offset: data_start, header_hash: hdr_hash, max_field_bytes: o.max_field_bytes, offsets };
let payload: Vec<u8> = match encode_index(&idx, &o) { Some(v) => v, None => break 'defer_20 Err(rt::OneOf3::B(index_too_large(&input_path, stride))) };
match reject_index_output_alias(input_os, &input_path, after, &out_os, &out_display) { Ok(v) => v, Err(e) => break 'defer_20 Err(match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) }) };
// Fs.write_os publishes durably via an exclusive sibling temp file + fsync + atomic rename
// (cleaning up the temp file on any error), so concurrent readers never observe a half-written .idx.
if let Err(e) = rt::sys::fs::write_os(&out_os, &payload) { break 'defer_20 Err(rt::OneOf3::C(e.with_path(&out_display))); }
Ok(0)
};
let _ = match 'try_26: {
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_20__
}
