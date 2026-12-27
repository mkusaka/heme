//! `apps/bawk2/record.blood`.
use crate::*;

pub(crate) const IO_CHUNK: u64 = 65_536;

pub(crate) const COMPACT_THRESHOLD: u64 = 32_768;

pub(crate) const SMALL_READ_MARK: u64 = 4_088;

pub(crate) const MAX_REBUILD_RESERVE: u64 = 1_048_576;

/// Tag bit (bit 63) inside `FieldRef.hi_tag` distinguishing a modified field index (`mod_fields[lo]`)
/// from an unmodified 0-based byte span (`lo..hi_tag`). Safe because `MAX_STR_BYTES = 1 GiB`.
pub const FIELD_MOD_BIT: u64 = 1u64 << 63;

/// Packed 16-byte field entry inside `RecordState.fields`.
/// Unmodified spans store 0-based `u64` byte offsets relative to the active record start
/// (`rec.owned_rec[lo..hi]` when `is_owned`, or `reader_buf[borrow_lo + lo..borrow_lo + hi]`
/// when borrowed), so `detach_rec0` preserves every existing span without rebasing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct FieldRef {
pub lo: u64,
pub hi_tag: u64,
}
rt::shown_piece!(FieldRef);
impl std::fmt::Display for FieldRef {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FieldRef {{ lo: {}, hi_tag: {} }}", self.lo, self.hi_tag)
}
}

impl FieldRef {
#[inline(always)]
pub fn span(lo: u64, hi: u64) -> FieldRef {
FieldRef { lo, hi_tag: hi }
}
}

impl FieldRef {
#[inline(always)]
pub fn modified(idx: u32) -> FieldRef {
FieldRef { lo: idx as u64, hi_tag: FIELD_MOD_BIT }
}
}

impl FieldRef {
#[inline(always)]
pub fn is_modified(self) -> bool {
(self.hi_tag & FIELD_MOD_BIT) != 0
}
}

impl FieldRef {
#[inline(always)]
pub fn mod_idx(self) -> u32 {
self.lo as u32
}
}

impl FieldRef {
#[inline(always)]
pub fn hi(self) -> u64 {
self.hi_tag
}
}

/// Structurally linear backing source for an `InputReader`.
#[derive(Debug)]
pub enum ReaderSource {
Closed,
Stdin,
File(Fd),
Pipe(ReadPipeChild),
Mem,
}

/// Streaming input reader starting empty (staying inside 4 KiB on tiny streams) and scaling to
/// a reused 64 KiB buffer on multi-chunk streams. `buf_gen` increments whenever `buf` is reset,
/// compacted, refilled, or edited in place so borrowed output slices cannot outlive it.
#[derive(Debug)]
pub struct InputReader {
pub id: u32,
pub buf_gen: u64,
pub src: ReaderSource,
pub buf: std::rc::Rc<Bytes>,
pub pos: u64,
pub eof: bool,
pub at_stream_start: bool,
pub has_filled_4k: bool,
}

impl InputReader {
pub fn closed(id: u32) -> InputReader {
InputReader { id, buf_gen: 0, src: ReaderSource::Closed, buf: std::rc::Rc::new(Bytes::new()), pos: 0, eof: true, at_stream_start: false, has_filled_4k: false }
}
}

impl InputReader {
pub fn from_stdin(id: u32) -> InputReader {
InputReader { id, buf_gen: 0, src: ReaderSource::Stdin, buf: std::rc::Rc::new(Bytes::new()), pos: 0, eof: false, at_stream_start: true, has_filled_4k: false }
}
}

impl InputReader {
pub fn from_mem(id: u32, data: Bytes) -> InputReader {
InputReader { id, buf_gen: 0, src: ReaderSource::Mem, buf: std::rc::Rc::new(data), pos: 0, eof: true, at_stream_start: true, has_filled_4k: true }
}
}

pub(crate) fn close_reader_source(src: ReaderSource) {
match src {
ReaderSource::Closed | ReaderSource::Stdin | ReaderSource::Mem => {},
ReaderSource::File(fd) => rt::sys::fs::close_quiet(fd),
ReaderSource::Pipe(child) => {
let _ = rt::ReadPipeChild::close(child).ok();
},
}
}

impl InputReader {
pub fn close(self) {
let InputReader { src, .. } = self;
close_reader_source(src);
}
}

impl InputReader {
/// Replaces `r.src` with `next_src`, resets reader framing state, and returns the previous source
/// so callers (such as `close(cmd)`) can observe a closed pipe's wait status.
pub fn take_source(&mut self, next_src: ReaderSource) -> ReaderSource {
let prev: ReaderSource = std::mem::replace(&mut self.src, next_src);
rt::own_mut(&mut self.buf).clear();
self.pos = 0;
self.buf_gen += 1;
self.eof = matches!(self.src, ReaderSource::Closed) || matches!(self.src, ReaderSource::Mem);
self.at_stream_start = true;
self.has_filled_4k = false;
prev
}
}

impl InputReader {
/// Replaces `r.src` with `next_src`, closing the previous `Fd` or `ReadPipeChild` if any.
pub fn reset_source(&mut self, next_src: ReaderSource) {
let prev: ReaderSource = self.take_source(next_src);
close_reader_source(prev);
}
}

/// Active record state with lazy 0-based `FieldRef` splitting and snapshotted `saved_fs`.
/// Invariant: `split_done == false && split_cursor == rec_len` (with `rec_len > 0`) holds iff a
/// non-whitespace separator ended right at `rec_len` and its trailing empty field is pending.
#[derive(Debug)]
pub struct RecordState {
pub is_owned: bool,
pub borrow_lo: u64,
pub borrow_hi: u64,
pub owned_rec: std::rc::Rc<Bytes>,
pub saved_fs: FsSnap,
pub fields: Vec<FieldRef>,
pub mod_fields: Vec<Val>,
pub mod_count: u64,
pub split_cursor: u64,
pub split_done: bool,
pub rec0_dirty: bool,
pub rec0_strnum: bool,
/// Exact assigned `Val` (`Int`, `Float`, or `Uninit` — never owns a `StrPool` `StrId`)
/// when `$0` was written directly via `$0 = expr` or `++$0`/`--$0`.
/// Invariant: `rec0_val is .Some(_)` implies `is_owned && !rec0_dirty && !rec0_strnum`.
pub rec0_val: Option<Val>,
pub gen_: u64,
pub last_hash_fk: u32,
pub last_hash_val: u64,
}

impl RecordState {
pub fn new() -> RecordState {
RecordState { is_owned: true, borrow_lo: 0, borrow_hi: 0, owned_rec: std::rc::Rc::new(Bytes::new()), saved_fs: FsSnap::DefaultSpace, fields: Vec::new(), mod_fields: Vec::new(), mod_count: 0, split_cursor: 0, split_done: true, rec0_dirty: false, rec0_strnum: false, rec0_val: None, gen_: 0, last_hash_fk: 0, last_hash_val: 0 }
}
}

pub(crate) fn clear_mod_fields(rec: &mut RecordState, pool: &mut StrPool) {
let n: u64 = rec.mod_fields.len() as u64;
if n > 0 {
for i in 0..n {
drop_slot(pool, &mut rec.mod_fields[i as usize]);
}
rec.mod_fields.clear();
}
rec.mod_count = 0;
}

impl RecordState {
/// Drops all `mod_fields` `StrId`s into `pool` and clears record state for a new record.
pub fn reset(&mut self, pool: &mut StrPool) {
clear_mod_fields(self, pool);
self.fields.clear();
rt::own_mut(&mut self.owned_rec).clear();
self.is_owned = true;
self.borrow_lo = 0;
self.borrow_hi = 0;
self.split_cursor = 0;
self.split_done = true;
self.rec0_dirty = false;
self.rec0_strnum = false;
self.rec0_val = None;
self.last_hash_val = 0;
self.gen_ += 1;
}
}

impl RecordState {
/// Copies borrowed `$0` into `rec.owned_rec` if currently backed by `reader_buf`.
/// Existing `FieldRef.span` entries stay valid without rebasing because spans are 0-based.
pub fn detach_rec0(&mut self, reader_buf: &[u8]) {
if !self.is_owned {
rt::own_mut(&mut self.owned_rec).clear();
if self.borrow_hi > self.borrow_lo {
rt::push_bytes(rt::own_mut(&mut self.owned_rec), &reader_buf[self.borrow_lo as usize..self.borrow_hi as usize]);
}
self.is_owned = true;
self.borrow_lo = 0;
self.borrow_hi = 0;
}
}
}

// ============================================================================
// Internal `Bytes` / I/O Helpers (isolated for future `std` migration)
// ============================================================================
pub(crate) fn format_io_error(err: &IoError) -> RuntimeError {
let mut msg: Str = Str::lit("error reading input: ");
rt::Piece::put(err, &mut msg);
RuntimeError { msg, safe: false }
}

pub(crate) fn format_regex_error(err: &RegexError) -> RuntimeError {
match err {
RegexError::Invalid(msg) => RuntimeError { msg: rt::owned(&msg), safe: false },
RegexError::TooDeep => RuntimeError { msg: Str::lit("regex RS nesting exceeds limit"), safe: false },
RegexError::BudgetExceeded => RuntimeError { msg: Str::lit("regex cache budget exceeded"), safe: false },
}
}

/// Drops consumed prefix bytes while retaining 1 consumed sentinel byte once `!at_stream_start`,
/// keeping `pos >= 1` so `^` anchoring (`anchor_zero = 0`) in regex `RS` never fires mid-stream.
pub(crate) fn compact_reader_buf(r: &mut InputReader) {
if r.pos == 0 {
return;
}
if r.at_stream_start {
rt::own_mut(&mut r.buf).drain(..r.pos as usize);
r.pos = 0;
r.buf_gen += 1;
} else if r.pos > 1 {
rt::own_mut(&mut r.buf).drain(..(r.pos - 1) as usize);
r.pos = 1;
r.buf_gen += 1;
}
}

pub(crate) fn read_source_once(src: &ReaderSource, buf: &mut Bytes) -> Result<u64, IoError> {
match src {
ReaderSource::Stdin => rt::sys::stdio::read_in(buf),
ReaderSource::File(fd) => rt::sys::fs::read_some(*fd, buf),
ReaderSource::Closed | ReaderSource::Mem | ReaderSource::Pipe(..) => Ok(0),
}
}

pub(crate) fn read_pipe_once(r: &mut InputReader) -> Result<u64, IoError> {
let prev: ReaderSource = std::mem::replace(&mut r.src, ReaderSource::Closed);
match prev {
ReaderSource::Pipe(child) => {
let mut c: ReadPipeChild = child;
let rr: Result<u64, IoError> = match 'try_2: {
Ok(Ok(match rt::ReadPipeChild::read_some(&mut c, rt::own_mut(&mut r.buf)) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let gone: ReaderSource = std::mem::replace(&mut r.src, ReaderSource::Pipe(c));
close_reader_source(gone);
match rr {
Ok(n) => Ok(n),
Err(e) => Err(e),
}
},
other => {
let gone: ReaderSource = std::mem::replace(&mut r.src, other);
close_reader_source(gone);
Ok(0)
},
}
}

/// Compacts consumed prefix bytes when worthwhile and appends another chunk from `r.src`.
/// Returns `true` if at least one byte arrived, `false` on EOF.
pub(crate) fn fill_reader_more(r: &mut InputReader) -> Result<bool, RuntimeError> {
if r.eof {
return Ok(false);
}
if r.pos >= COMPACT_THRESHOLD || (r.pos > 1 && r.buf.len() as u64 > IO_CHUNK - 4_096) {
compact_reader_buf(r);
}
if r.has_filled_4k && (r.buf.len() as u64) < IO_CHUNK {
{ let spare__ = IO_CHUNK - r.buf.len() as u64; bytes_reserve(rt::own_mut(&mut r.buf), spare__) };
}
let before: u64 = r.buf.len() as u64;
let got: u64 = if matches!(r.src, ReaderSource::Pipe(..)) {
read_pipe_once(r).map_err(|err| format_io_error(&err))?
} else {
read_source_once(&r.src, rt::own_mut(&mut r.buf)).map_err(|err| format_io_error(&err))?
};
if got == 0 || r.buf.len() as u64 == before {
r.eof = true;
return Ok(false);
}
r.buf_gen += 1;
if r.buf.len() as u64 >= SMALL_READ_MARK {
r.has_filled_4k = true;
}
Ok(true)
}

// ============================================================================
// Record Framing (`RS`: single-byte, paragraph, streaming literal, regex)
// ============================================================================
/// Returns a complete single-byte-delimited record already in `r.buf` without allocation.
/// When `crlf` is `true` and `sep == '\n'`, strips one `\r` immediately preceding `\n`.
#[inline(always)]
pub(crate) fn rec_mask64(s: &[u8], at: u64, b: u8) -> u64 {
let vb: U8x32 = U8x32::splat(b);
let w0_: &[_; 64] = rt::window(s, at);
let m0: u32 = U8x32::load(w0_, 0).eq(vb).bitmask();
let m1: u32 = U8x32::load(w0_, 32).eq(vb).bitmask();
m0 as u64 | ((m1 as u64) << 32)
}

#[cold]
pub(crate) fn take_delimited_far(view: &[u8], from: u64, len: u64, sep: u8) -> u64 {
rt::bytes::find_byte(view, from, len, sep)
}

#[inline(always)]
pub fn take_delimited_for(r: &mut InputReader, sep: u8, crlf: bool) -> Option<(u64, u64)> {
let len: u64 = r.buf.len() as u64;
let start: u64 = r.pos;
if start >= len {
return None;
}
let view = &r.buf[..];
let rem: u64 = len.wrapping_sub(start);
let hit: u64 = if rem >= 64 {
let m0: u64 = rec_mask64(view, start, sep);
if m0 != 0 {
start.wrapping_add(m0.trailing_zeros() as u64)
} else if rem >= 128 {
let m1: u64 = rec_mask64(view, start.wrapping_add(64), sep);
if m1 != 0 {
start.wrapping_add(64).wrapping_add(m1.trailing_zeros() as u64)
} else {
take_delimited_far(view, start.wrapping_add(128), len, sep)
}
} else {
take_delimited_far(view, start.wrapping_add(64), len, sep)
}
} else {
rt::bytes::find_byte(view, start, len, sep)
};
if hit >= len {
return None;
}
r.pos = hit.wrapping_add(1);
r.at_stream_start = false;
let end: u64 = if crlf && sep == b'\n' && hit > start && view[hit.wrapping_sub(1) as usize] == b'\r' {
hit.wrapping_sub(1)
} else {
hit
};
Some((start, end))
}

#[inline(always)]
pub(crate) fn take_eof_tail(r: &mut InputReader, blen: u64) -> Option<(u64, u64)> {
if r.pos >= blen {
return None;
}
let start: u64 = r.pos;
r.pos = blen;
r.at_stream_start = false;
Some((start, blen))
}

pub(crate) fn scan_single_byte_rs(r: &mut InputReader, sep: u8, crlf: bool) -> Result<Option<(u64, u64)>, RuntimeError> {
loop {
if let Some(span) = take_delimited_for(r, sep, crlf) {
return Ok(Some(span));
}
if r.eof {
return Ok({ let blen = r.buf.len() as u64; take_eof_tail(r, blen) });
}
let _ = fill_reader_more(r)?;
}
}

/// Compacts intra-paragraph `\r\n` pairs to `\n` in place inside `buf[start..end]`, leaving lone
/// interior `\r` and a trailing `\r` at `end - 1` untouched. Returns the compacted end offset.
pub(crate) fn compact_crlf_in_place(buf: &mut Bytes, start: u64, end: u64) -> u64 {
let first_cr: u64 = rt::bytes::find_byte(buf, start, end, b'\r');
if first_cr >= end {
return end;
}
let mut r_idx: u64 = first_cr;
let mut w_idx: u64 = first_cr;
while r_idx < end {
let b: u8 = buf[r_idx as usize];
if b == b'\r' && r_idx + 1 < end && buf[(r_idx + 1) as usize] == b'\n' {
buf[w_idx as usize] = b'\n';
w_idx += 1;
r_idx += 2;
} else {
if w_idx != r_idx {
buf[w_idx as usize] = b;
}
w_idx += 1;
r_idx += 1;
}
}
w_idx
}

/// Advances past complete `\n` and `\r\n` sequences inside `view[from..blen]`, stopping before a
/// trailing `\r` at `blen - 1` so the next call resolves any chunk-split `\r|\n`.
#[inline]
pub(crate) fn skip_crlf_blank_tail(view: &[u8], from: u64, blen: u64) -> u64 {
let mut skip_end: u64 = from;
while skip_end < blen {
let b: u8 = view[skip_end as usize];
if b == b'\n' {
skip_end += 1;
} else if b == b'\r' && skip_end + 1 < blen && view[(skip_end + 1) as usize] == b'\n' {
skip_end += 2;
} else {
break;
}
}
skip_end
}

pub(crate) fn scan_paragraph_rs(r: &mut InputReader, crlf: bool) -> Result<Option<(u64, u64)>, RuntimeError> {
loop {
let blen: u64 = r.buf.len() as u64;
let mut need_more: bool = false;
while r.pos < blen {
let b: u8 = r.buf[r.pos as usize];
if b == b'\n' {
r.pos = r.pos.wrapping_add(1);
} else if crlf && b == b'\r' {
if r.pos.wrapping_add(1) < blen {
if r.buf[r.pos.wrapping_add(1) as usize] == b'\n' {
r.pos = r.pos.wrapping_add(2);
} else {
break;
}
} else {
if !r.eof {
need_more = true;
}
break;
}
} else {
break;
}
}
if !need_more && r.pos < blen {
break;
}
if r.eof {
if r.pos >= blen {
return Ok(None);
}
break;
}
let _ = fill_reader_more(r)?;
}
let mut search_from: u64 = r.pos;
loop {
let blen: u64 = r.buf.len() as u64;
let mut cur: u64 = search_from;
let mut found: bool = false;
let mut found_end: u64 = 0;
let mut found_skip: u64 = 0;
{
let view = &r.buf[..];
while cur < blen {
let nl: u64 = rt::bytes::find_byte(view, cur, blen, b'\n');
if nl >= blen {
cur = blen;
break;
}
if nl.wrapping_add(1) >= blen {
cur = nl;
break;
}
let next_b: u8 = view[nl.wrapping_add(1) as usize];
let sep_len: u64 = if next_b == b'\n' {
2
} else if crlf && next_b == b'\r' {
if nl.wrapping_add(2) >= blen {
cur = nl;
break;
}
if view[nl.wrapping_add(2) as usize] == b'\n' {
3
} else {
0
}
} else {
0
};
if sep_len > 0 {
found = true;
found_end = if crlf && nl > r.pos && view[nl.wrapping_sub(1) as usize] == b'\r' {
nl.wrapping_sub(1)
} else {
nl
};
found_skip = if crlf {
skip_crlf_blank_tail(view, nl.wrapping_add(sep_len), blen)
} else {
let mut se: u64 = nl.wrapping_add(2);
while se < blen && view[se as usize] == b'\n' {
se = se.wrapping_add(1);
}
se
};
break;
}
cur = nl.wrapping_add(1);
}
}
if !found && r.eof {
if r.pos >= blen {
return Ok(None);
}
let mut rec_end: u64 = blen;
while rec_end > r.pos && r.buf[rec_end.wrapping_sub(1) as usize] == b'\n' {
rec_end = rec_end.wrapping_sub(1);
if crlf && rec_end > r.pos && r.buf[rec_end.wrapping_sub(1) as usize] == b'\r' {
rec_end = rec_end.wrapping_sub(1);
}
}
found = true;
found_end = rec_end;
found_skip = blen;
}
if found {
let start: u64 = r.pos;
r.pos = found_skip;
r.at_stream_start = false;
let out_end: u64 = if crlf {
let oe: u64 = compact_crlf_in_place(rt::own_mut(&mut r.buf), start, found_end);
if oe != found_end {
r.buf_gen = r.buf_gen.wrapping_add(1);
}
oe
} else {
found_end
};
return Ok(Some((start, out_end)));
}
let old_pos: u64 = r.pos;
let _ = fill_reader_more(r)?;
let consumed: u64 = old_pos.wrapping_sub(r.pos);
search_from = if cur >= consumed {
cur.wrapping_sub(consumed)
} else {
r.pos
};
}
}

/// Returns `true` iff `pat` contains no POSIX ERE metacharacters.
pub(crate) fn is_pure_literal_ere(pat: &[u8]) -> bool {
for i in 0..pat.len() as u64 {
let c: u8 = pat[i as usize];
if c == b'^' || c == b'$' || c == b'.' || c == b'*' || c == b'+' || c == b'?' || c == b'(' || c == b')' || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == b'|' || c == b'\\' {
return false;
}
}
true
}

/// Valid UTF-8 is self-synchronizing, so byte-level literal matches in UTF-8 mode always align
/// on character-unit boundaries even in streams with isolated malformed bytes.
#[inline]
pub(crate) fn is_streaming_literal_rs(rs: &[u8], enc: Encoding) -> bool {
if !is_pure_literal_ere(rs) {
return false;
}
if matches!(enc, Encoding::Single) {
return true;
}
rt::bytes::is_valid_utf8(rs)
}

/// True streaming scanner for fixed literal multi-char `RS` (`L = rs.len >= 2`), keeping only a
/// bounded `L - 1` byte carry across refills and delegating search to `utf.find_bytes_from`.
pub(crate) fn scan_literal_rs(r: &mut InputReader, rs: &[u8]) -> Result<Option<(u64, u64)>, RuntimeError> {
let needle_len: u64 = rs.len() as u64;
let mut search_from: u64 = r.pos;
loop {
let blen: u64 = r.buf.len() as u64;
if search_from <= blen && blen - search_from >= needle_len {
match find_bytes_from(&*r.buf, search_from, rs) {
Some(hit) => {
let start: u64 = r.pos;
r.pos = hit + needle_len;
r.at_stream_start = false;
return Ok(Some((start, hit)));
},
None => {
search_from = blen - (needle_len - 1);
},
}
}
if r.eof {
return Ok(take_eof_tail(r, blen));
}
let old_pos: u64 = r.pos;
let _ = fill_reader_more(r)?;
let consumed: u64 = old_pos - r.pos;
search_from = if search_from >= consumed {
search_from - consumed
} else {
r.pos
};
}
}

/// Buffers remaining bytes of `r` through EOF (retaining at most 1 consumed sentinel byte for
/// `^` anchoring), failing `RuntimeError` if unconsumed bytes exceed `limit`.
pub(crate) fn buffer_to_eof_bounded(r: &mut InputReader, limit: u64) -> Result<bool, RuntimeError> {
if !r.eof {
compact_reader_buf(r);
loop {
let blen: u64 = r.buf.len() as u64;
if blen > r.pos && blen - r.pos > limit {
return Err(RuntimeError { msg: Str::lit("regex RS input exceeds maximum buffered size"), safe: false });
}
if r.eof {
break;
}
let _ = fill_reader_more(r)?;
}
}
let final_len: u64 = r.buf.len() as u64;
if final_len > r.pos && final_len - r.pos > limit {
return Err(RuntimeError { msg: Str::lit("regex RS input exceeds maximum buffered size"), safe: false });
}
Ok(r.pos < final_len)
}

pub(crate) fn finish_regex_rs(r: &mut InputReader, chosen: Option<MatchSpan>, blen: u64) -> (u64, u64) {
let start: u64 = r.pos;
r.at_stream_start = false;
match chosen {
Some(sp) => {
r.pos = sp.hi;
(start, sp.lo)
},
None => {
r.pos = blen;
(start, blen)
},
}
}

/// General regex `RS` scanner: buffers through EOF up to `limit` (`MAX_REGEX_RS_BYTES`)
/// so leftmost-longest semantics (`"a.*z|b"` on `"abx" + "z"`) never commit prematurely.
pub(crate) fn scan_regex_rs_cached(r: &mut InputReader, rs: &[u8], re_cache: &mut RegexCache, enc: Encoding, limit: u64) -> Result<Option<(u64, u64)>, RuntimeError> {
if !buffer_to_eof_bounded(r, limit)? {
return Ok(None);
}
let handle: RegexHandle = re_cache.get_or_compile(rs, enc, false, false).map_err(|err| format_regex_error(&err))?;
let blen: u64 = r.buf.len() as u64;
let mut search_from: u64 = r.pos;
let mut chosen: Option<MatchSpan> = None;
while search_from <= blen {
match re_cache.find_from(handle, &*r.buf, search_from, 0) {
None => break,
Some(sp) => {
if sp.hi > sp.lo {
chosen = Some(sp);
break;
}
if sp.lo >= blen {
break;
}
search_from = sp.lo + decode_unit(&*r.buf, sp.lo, enc).byte_len;
},
}
}
Ok(Some(finish_regex_rs(r, chosen, blen)))
}

// ============================================================================
// Snapshotted `FS` & Lazy SIMD Field Splitting
// ============================================================================
#[inline]
pub(crate) fn promote_paragraph_fs(fs_snap: FsSnap) -> FsSnap {
match fs_snap {
FsSnap::SingleByte(sep) => if sep == b'\n' {
fs_snap
} else {
FsSnap::ParagraphByte(sep)
},
FsSnap::Regex(handle) => FsSnap::ParagraphRegex(handle),
_ => fs_snap,
}
}

#[inline(always)]
pub fn accept_borrowed_record_fast(rec: &mut RecordState, pool: &mut StrPool, lo: u64, hi: u64, fs_snap: FsSnap) {
if !rec.mod_fields.is_empty() {
clear_mod_fields(rec, pool);
}
rec.fields.clear();
if !rec.owned_rec.is_empty() {
rt::own_mut(&mut rec.owned_rec).clear();
}
rec.is_owned = false;
rec.borrow_lo = lo;
rec.borrow_hi = hi;
rec.saved_fs = fs_snap;
rec.split_cursor = 0;
rec.split_done = lo == hi;
rec.rec0_dirty = false;
rec.rec0_strnum = true;
rec.rec0_val = None;
rec.last_hash_val = 0;
rec.gen_ = rec.gen_.wrapping_add(1);
}

pub(crate) fn accept_borrowed_record(rec: &mut RecordState, pool: &mut StrPool, lo: u64, hi: u64, fs_snap: FsSnap, is_paragraph: bool) {
if rec.mod_fields.is_empty() {
rec.mod_count = 0;
}
let snap: FsSnap = if is_paragraph {
promote_paragraph_fs(fs_snap)
} else {
fs_snap
};
accept_borrowed_record_fast(rec, pool, lo, hi, snap);
}

/// 32-byte SIMD scan for the first `' '`, `'\t'`, or `'\n'` at or after `from` in `rec`.
#[inline(always)]
pub(crate) fn find_awk_ws(rec: &[u8], from: u64) -> u64 {
let n: u64 = rec.len() as u64;
let mut at: u64 = from;
if at <= n && n.wrapping_sub(at) >= 32 {
let vsp: U8x32 = U8x32::splat(b' ');
let vtb: U8x32 = U8x32::splat(b'\t');
let vnl: U8x32 = U8x32::splat(b'\n');
while n.wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(rec, at as usize);
let m: u32 = (v.eq(vsp) | v.eq(vtb) | v.eq(vnl)).bitmask();
if m != 0 {
return at.wrapping_add((m as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
}
while at < n {
let b: u8 = rec[at as usize];
if b == b' ' || b == b'\t' || b == b'\n' {
return at;
}
at = at.wrapping_add(1);
}
n
}

/// 32-byte SIMD scan for the first byte NOT in `{' ', '\t', '\n'}` at or after `from` in `rec`.
#[inline(always)]
pub(crate) fn skip_awk_ws(rec: &[u8], from: u64) -> u64 {
let n: u64 = rec.len() as u64;
let mut at: u64 = from;
while at < n {
let b: u8 = rec[at as usize];
if b != b' ' && b != b'\t' && b != b'\n' {
return at;
}
at = at.wrapping_add(1);
if n.wrapping_sub(at) >= 32 && (rec[at as usize] == b' ' || rec[at as usize] == b'\t' || rec[at as usize] == b'\n') {
let vsp: U8x32 = U8x32::splat(b' ');
let vtb: U8x32 = U8x32::splat(b'\t');
let vnl: U8x32 = U8x32::splat(b'\n');
while n.wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(rec, at as usize);
let ws_mask: u32 = (v.eq(vsp) | v.eq(vtb) | v.eq(vnl)).bitmask();
if ws_mask != 0xffff_ffff {
return at.wrapping_add(((ws_mask ^ 0xffff_ffff) as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
}
}
n
}

#[inline(always)]
pub(crate) fn drain_ws_chunk(rec: &[u8], ws_mask: u64, non_ws_all: u64, width: u64, want: u64, fields: &mut Vec<FieldRef>, cur: &mut u64) {
let mut off: u64 = 0;
while off < width && (fields.len() as u64) < want {
let rem_non_ws: u64 = non_ws_all.wrapping_shr(off as u32);
if rem_non_ws == 0 {
*cur = (*cur).wrapping_add(width);
off = width.wrapping_add(1);
break;
}
let tok_off: u64 = off.wrapping_add(rem_non_ws.trailing_zeros() as u64);
let tok_lo: u64 = (*cur).wrapping_add(tok_off);
let rem_ws: u64 = ws_mask.wrapping_shr(tok_off as u32);
if rem_ws == 0 {
let tok_hi: u64 = find_awk_ws(rec, (*cur).wrapping_add(width));
fields.push(FieldRef::span(tok_lo, tok_hi));
*cur = tok_hi;
off = width.wrapping_add(1);
break;
}
let tok_len: u64 = rem_ws.trailing_zeros() as u64;
fields.push(FieldRef::span(tok_lo, tok_lo.wrapping_add(tok_len)));
off = tok_off.wrapping_add(tok_len);
}
if off <= width {
*cur = (*cur).wrapping_add(off);
}
}

#[inline(always)]
pub(crate) fn rec_mask32(rec: &[u8], at: u64, sep: u8) -> u64 {
let vsep: U8x32 = U8x32::splat(sep);
U8x32::load(rec, at as usize).eq(vsep).bitmask() as u64
}

/// Bitmask of `sep` in `rec[scan_from..n]` via one overlapping 32-byte load.
/// Requires `n >= 32`, `n <= rec.len()`, `scan_from < n`, and `n - scan_from < 32`.
#[inline(always)]
pub(crate) fn rec_tail_mask32(rec: &[u8], scan_from: u64, n: u64, sep: u8) -> u64 {
let tail_at: u64 = n.wrapping_sub(32);
rec_mask32(rec, tail_at, sep).wrapping_shr(scan_from.wrapping_sub(tail_at) as u32)
}

#[inline(always)]
pub(crate) fn drain_nth_mask(mask_in: u64, scan_from: u64, cur: &mut u64, rem: &mut u64) -> Option<(u64, u64)> {
let mut mask: u64 = mask_in;
while mask != 0 {
let hit: u64 = scan_from.wrapping_add(mask.trailing_zeros() as u64);
if *rem == 1 {
return Some((*cur, hit));
}
*rem = (*rem).wrapping_sub(1);
*cur = hit.wrapping_add(1);
mask = mask & mask.wrapping_sub(1);
}
None
}

pub(crate) fn split_default_space(rec: &[u8], want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
while (fields.len() as u64) < want && cur <= n && n.wrapping_sub(cur) >= 64 {
let ws_mask: u64 = rt::bytes::mask64_3(rec, cur, b' ', b'\t', b'\n');
if ws_mask == 0xffff_ffff_ffff_ffff {
cur = cur.wrapping_add(64);
continue;
}
let non_ws_all: u64 = ws_mask ^ 0xffff_ffff_ffff_ffff;
drain_ws_chunk(rec, ws_mask, non_ws_all, 64, want, fields, &mut cur);
if cur >= n {
*cursor = n;
*done = true;
return;
}
}
if (fields.len() as u64) < want && cur <= n && n.wrapping_sub(cur) >= 32 {
let vsp: U8x32 = U8x32::splat(b' ');
let vtb: U8x32 = U8x32::splat(b'\t');
let vnl: U8x32 = U8x32::splat(b'\n');
let v: U8x32 = U8x32::load(rec, cur as usize);
let ws_m: u64 = (v.eq(vsp) | v.eq(vtb) | v.eq(vnl)).bitmask() as u64;
let non_m: u64 = (ws_m ^ 0xffff_ffff) & 0xffff_ffff;
drain_ws_chunk(rec, ws_m, non_m, 32, want, fields, &mut cur);
if cur >= n {
*cursor = n;
*done = true;
return;
}
}
while (fields.len() as u64) < want {
let tok_lo: u64 = skip_awk_ws(rec, cur);
if tok_lo >= n {
*cursor = n;
*done = true;
return;
}
let tok_hi: u64 = find_awk_ws(rec, tok_lo.wrapping_add(1));
fields.push(FieldRef::span(tok_lo, tok_hi));
cur = tok_hi;
if cur >= n {
*cursor = n;
*done = true;
return;
}
}
*cursor = cur;
}

#[inline]
pub(crate) fn drain_sep_mask(mask_in: u64, scan_from: u64, want: u64, fields: &mut Vec<FieldRef>, cur: &mut u64) {
let mut mask: u64 = mask_in;
while mask != 0 && (fields.len() as u64) < want {
let hit: u64 = scan_from.wrapping_add(mask.trailing_zeros() as u64);
fields.push(FieldRef::span(*cur, hit));
*cur = hit.wrapping_add(1);
mask = mask & mask.wrapping_sub(1);
}
}

pub(crate) fn split_byte_core(rec: &[u8], sep: u8, also_nl: bool, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
let mut scan_from: u64 = cur;
while (fields.len() as u64) < want && scan_from <= n && n.wrapping_sub(scan_from) >= 64 {
let mask: u64 = if also_nl {
rt::bytes::mask64_2(rec, scan_from, sep, b'\n')
} else {
rec_mask64(rec, scan_from, sep)
};
if mask != 0 {
drain_sep_mask(mask, scan_from, want, fields, &mut cur);
}
scan_from = scan_from.wrapping_add(64);
}
if !also_nl && (fields.len() as u64) < want && n >= 32 && scan_from < n {
if n.wrapping_sub(scan_from) >= 32 {
let mask: u64 = rec_mask32(rec, scan_from, sep);
if mask != 0 {
drain_sep_mask(mask, scan_from, want, fields, &mut cur);
}
scan_from = scan_from.wrapping_add(32);
}
if (fields.len() as u64) < want && scan_from < n {
let mask: u64 = rec_tail_mask32(rec, scan_from, n, sep);
if mask != 0 {
drain_sep_mask(mask, scan_from, want, fields, &mut cur);
}
scan_from = n;
}
}
if also_nl {
while (fields.len() as u64) < want {
if cur == n {
fields.push(FieldRef::span(n, n));
*cursor = n;
*done = true;
return;
}
let hit: u64 = rt::bytes::find_byte2(rec, scan_from, n, sep, b'\n');
if hit >= n {
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
return;
}
fields.push(FieldRef::span(cur, hit));
cur = hit.wrapping_add(1);
scan_from = cur;
}
} else {
let mut i: u64 = scan_from;
while i < n && (fields.len() as u64) < want {
if rec[i as usize] == sep {
fields.push(FieldRef::span(cur, i));
cur = i.wrapping_add(1);
}
i = i.wrapping_add(1);
}
if (fields.len() as u64) < want {
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
return;
}
}
*cursor = cur;
}

pub(crate) fn split_single_byte(rec: &[u8], sep: u8, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
split_byte_core(rec, sep, false, want, fields, cursor, done);
}

pub(crate) fn split_paragraph_byte(rec: &[u8], sep: u8, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
split_byte_core(rec, sep, true, want, fields, cursor, done);
}

pub(crate) fn split_empty_chars(rec: &[u8], enc: Encoding, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
while (fields.len() as u64) < want && cur < n {
let step: u64 = if matches!(enc, Encoding::Single) || rec[cur as usize] < 0x80 {
1
} else {
decode_unit(rec, cur, enc).byte_len
};
fields.push(FieldRef::span(cur, cur.wrapping_add(step)));
cur = cur.wrapping_add(step);
}
*cursor = cur;
if cur >= n {
*done = true;
}
}

/// Returns the leftmost-longest separator between `re_hit` and `[nl, nl + 1)` when `also_nl` is true.
#[inline]
pub(crate) fn select_regex_sep(re_hit: Option<MatchSpan>, nl: u64, n: u64, also_nl: bool) -> Option<MatchSpan> {
if !also_nl || nl >= n {
return re_hit;
}
let nl_span: MatchSpan = MatchSpan { lo: nl, hi: nl + 1 };
match re_hit {
None => Some(nl_span),
Some(sp) => if sp.lo < nl || (sp.lo == nl && sp.hi >= nl + 1) {
Some(sp)
} else {
Some(nl_span)
},
}
}

#[inline]
pub(crate) fn is_handle_paragraph_wrapped(cache: &RegexCache, handle: RegexHandle) -> bool {
if !cache.is_live(handle) {
return false;
}
matches!(&*cache.entries[handle.id as u64 as usize].re, Some(re) if re.paragraph_wrapped)
}

/// Applies one regex-separator lookup result; returns `true` when splitting has reached EOF.
#[inline]
pub(crate) fn apply_regex_sep_step(rec: &[u8], sep_opt: Option<MatchSpan>, enc: Encoding, fields: &mut Vec<FieldRef>, cur: &mut u64, search_at: &mut u64, cursor: &mut u64, done: &mut bool) -> bool {
let n: u64 = rec.len() as u64;
match sep_opt {
None => {
fields.push(FieldRef::span(*cur, n));
*cursor = n;
*done = true;
true
},
Some(sp) => {
if sp.hi <= sp.lo {
if sp.lo >= n {
fields.push(FieldRef::span(*cur, n));
*cursor = n;
*done = true;
return true;
}
*search_at = sp.lo + decode_unit(rec, sp.lo, enc).byte_len;
return false;
}
fields.push(FieldRef::span(*cur, sp.lo));
*cur = sp.hi;
*search_at = sp.hi;
false
},
}
}

pub(crate) fn split_regex_cached(rec: &[u8], handle: RegexHandle, also_nl: bool, enc: Encoding, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool, re_cache: &mut RegexCache) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
let Some(ridx) = re_cache.resolve_live_idx(handle) else {
if (fields.len() as u64) < want {
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
}
return;
};
if !also_nl {
if let Some((set, plus)) = re_cache.byteset_at_idx(ridx) {
split_byteset_loop(rec, set, set, plus, want, fields, cursor, done);
return;
}
if let Some((head, tail)) = re_cache.byteset_seq_at_idx(ridx) {
split_byteset_loop(rec, head, tail, true, want, fields, cursor, done);
return;
}
if cur == 0 && fields.is_empty() && (want == u64::MAX || n <= 256) && re_cache.fill_all_spans_idx(ridx, rec) {
let sc: u64 = re_cache.raw_span_len();
for i in 0..sc {
let sp: MatchSpan = re_cache.raw_span_at(i);
if sp.hi <= sp.lo {
continue;
}
fields.push(FieldRef::span(cur, sp.lo));
cur = sp.hi;
}
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
return;
}
}
split_regex_with(rec, also_nl, enc, want, fields, cursor, done, |rb, at| re_cache.find_from_idx(ridx, rb, at, 0));
}

#[inline(always)]
pub(crate) fn split_byteset_loop(rec: &[u8], head: ByteSet, tail: ByteSet, plus: bool, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
while (fields.len() as u64) < want {
if cur == n {
fields.push(FieldRef::span(n, n));
*cursor = n;
*done = true;
return;
}
match head.find_first(rec, cur) {
None => {
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
return;
},
Some(lo) => {
fields.push(FieldRef::span(cur, lo));
cur = if plus {
match tail.find_first_not(rec, lo.wrapping_add(1)) {
Some(e) => e,
None => n,
}
} else {
lo.wrapping_add(1)
};
},
}
}
*cursor = cur;
}

/// Same regex `FS` lazy splitting loop with a caller-supplied matcher callback (shared by `split_regex_cached` and unit tests).
pub(crate) fn split_regex_with(rec: &[u8], also_nl: bool, enc: Encoding, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool, mut find_at: impl FnMut(&[u8], u64) -> Option<MatchSpan>) {
let n: u64 = rec.len() as u64;
let mut cur: u64 = *cursor;
let mut search_at: u64 = cur;
while (fields.len() as u64) < want {
if cur == n {
fields.push(FieldRef::span(n, n));
*cursor = n;
*done = true;
return;
}
if search_at >= n {
fields.push(FieldRef::span(cur, n));
*cursor = n;
*done = true;
return;
}
let nl: u64 = if also_nl {
rt::bytes::find_byte(rec, search_at, n, b'\n')
} else {
n
};
let sep: Option<MatchSpan> = select_regex_sep(find_at(rec, search_at), nl, n, also_nl);
if apply_regex_sep_step(rec, sep, enc, fields, &mut cur, &mut search_at, cursor, done) {
return;
}
}
*cursor = cur;
}

#[inline]
pub(crate) fn split_non_regex_into(rec: &[u8], saved_fs: FsSnap, enc: Encoding, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool) -> bool {
if *done || fields.len() as u64 >= want {
return true;
}
if rec.is_empty() {
*done = true;
return true;
}
match saved_fs {
FsSnap::DefaultSpace => {
split_default_space(rec, want, fields, cursor, done);
true
},
FsSnap::SingleByte(sep) => {
split_single_byte(rec, sep, want, fields, cursor, done);
true
},
FsSnap::ParagraphByte(sep) => {
split_paragraph_byte(rec, sep, want, fields, cursor, done);
true
},
FsSnap::EmptyChars => {
split_empty_chars(rec, enc, want, fields, cursor, done);
true
},
FsSnap::Regex(..) | FsSnap::ParagraphRegex(..) => false,
}
}

pub(crate) fn split_fields_into(rec: &[u8], saved_fs: FsSnap, enc: Encoding, want: u64, fields: &mut Vec<FieldRef>, cursor: &mut u64, done: &mut bool, re_cache: &mut RegexCache) {
if split_non_regex_into(rec, saved_fs, enc, want, fields, cursor, done) {
return;
}
match saved_fs {
FsSnap::Regex(handle) => split_regex_cached(rec, handle, false, enc, want, fields, cursor, done, re_cache),
FsSnap::ParagraphRegex(handle) => {
let also_nl: bool = !is_handle_paragraph_wrapped(re_cache, handle);
split_regex_cached(rec, handle, also_nl, enc, want, fields, cursor, done, re_cache);
},
_ => {},
}
}

pub(crate) fn next_record_with_opts(r: &mut InputReader, rec: &mut RecordState, pool: &mut StrPool, rs: &[u8], fs_snap: FsSnap, re_cache: &mut RegexCache, enc: Encoding, crlf: bool, regex_rs_limit: u64) -> Result<bool, RuntimeError> {
let is_paragraph: bool = rs.is_empty();
let span_opt: Option<(u64, u64)> = if rs.len() == 1 {
scan_single_byte_rs(r, rs[0], crlf)?
} else if is_paragraph {
scan_paragraph_rs(r, crlf)?
} else if is_streaming_literal_rs(rs, enc) {
scan_literal_rs(r, rs)?
} else {
scan_regex_rs_cached(r, rs, re_cache, enc, regex_rs_limit)?
};
match span_opt {
Some((lo, hi)) => {
accept_borrowed_record(rec, pool, lo, hi, fs_snap, is_paragraph);
Ok(true)
},
None => Ok(false),
}
}

impl InputReader {
// ============================================================================
// Locked Public Entry Points
// ============================================================================
/// Reads the next record using `rs` (single-byte, empty/paragraph, fixed literal, or regex `RS`).
/// General regex `RS` buffers up to `MAX_REGEX_RS_BYTES` and fails `RuntimeError` if exceeded.
/// Preserves `rec` untouched on EOF (`false`) and `RuntimeError`; callers whose `rec` currently
/// borrows from `r` must call `rec.detach_rec0` (via `before_record_clobber`) before a call that
/// may refill or compact `r.buf`.
pub fn next_record(&mut self, rec: &mut RecordState, pool: &mut StrPool, rs: &[u8], fs_snap: FsSnap, re_cache: &mut RegexCache, enc: Encoding) -> Result<bool, RuntimeError> {
next_record_with_opts(self, rec, pool, rs, fs_snap, re_cache, enc, false, MAX_REGEX_RS_BYTES)
}
}

/// Splits an arbitrary borrowed slice `src` into `fields` without copying `src`.
#[inline]
pub fn split_slice_fast_byte(src: &[u8], sep: u8, fields: &mut Vec<FieldRef>) {
fields.clear();
if src.is_empty() {
return;
}
let mut cursor: u64 = 0;
let mut done: bool = false;
split_single_byte(src, sep, u64::MAX, fields, &mut cursor, &mut done);
}

#[inline]
pub fn split_slice_fast_ws(src: &[u8], fields: &mut Vec<FieldRef>) {
fields.clear();
if src.is_empty() {
return;
}
let mut cursor: u64 = 0;
let mut done: bool = false;
split_default_space(src, u64::MAX, fields, &mut cursor, &mut done);
}

pub fn split_slice_fields(src: &[u8], snap: FsSnap, enc: Encoding, fields: &mut Vec<FieldRef>, re_cache: &mut RegexCache) {
fields.clear();
if src.is_empty() {
return;
}
let mut cursor: u64 = 0;
let mut done: bool = false;
split_fields_into(src, snap, enc, u64::MAX, fields, &mut cursor, &mut done, re_cache);
}

#[cold]
pub(crate) fn ensure_field_slow(rec: &mut RecordState, want: u64, reader_buf: &[u8], re_cache: &mut RegexCache, enc: Encoding) {
if rec.is_owned {
{ let saved_fs = rec.saved_fs; split_fields_into(&*rec.owned_rec, saved_fs, enc, want, &mut rec.fields, &mut rec.split_cursor, &mut rec.split_done, re_cache) }
} else {
{ let item_32__ = &reader_buf[rec.borrow_lo as usize..rec.borrow_hi as usize]; let saved_fs = rec.saved_fs; split_fields_into(item_32__, saved_fs, enc, want, &mut rec.fields, &mut rec.split_cursor, &mut rec.split_done, re_cache) }
}
}

/// Returns `(nl_mask, ws_mask)` for `buf[at..at + 64]` under default AWK whitespace (`' '`, `'\t'`, `'\n'`).
#[inline(always)]
pub fn ws_line_masks64(buf: &[u8], at: u64) -> (u64, u64) {
assert!(at <= buf.len() as u64 && (buf.len() as u64).wrapping_sub(at) >= 64);
let vsp: U8x32 = U8x32::splat(b' ');
let vtb: U8x32 = U8x32::splat(b'\t');
let vnl: U8x32 = U8x32::splat(b'\n');
let w1_: &[_; 64] = rt::window(buf, at);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let nl0: M8x32 = v0.eq(vnl);
let nl1: M8x32 = v1.eq(vnl);
let nl_m: u64 = nl0.bitmask() as u64 | ((nl1.bitmask() as u64) << 32);
let ws0: u32 = (v0.eq(vsp) | v0.eq(vtb) | nl0).bitmask();
let ws1: u32 = (v1.eq(vsp) | v1.eq(vtb) | nl1).bitmask();
(nl_m, ws0 as u64 | ((ws1 as u64) << 32))
}

/// Scans one `width`-byte (`16`, `32`, or `64`) whitespace bitmask starting at a non-token boundary
/// (`cur`). Returns `.Some((lo, hi))` if the `rem`-th remaining token starts inside `[cur, cur + width)`.
#[inline(always)]
pub(crate) fn ws_mask_step_nth(rec: &[u8], ws_m: u64, valid_m: u64, width: u64, cur: &mut u64, rem: &mut u64) -> Option<(u64, u64)> {
let non_m: u64 = (ws_m ^ valid_m) & valid_m;
let starts: u64 = non_m & ((non_m << 1) ^ valid_m);
let cnt: u64 = starts.count_ones() as u64;
if *rem <= cnt {
let mut s: u64 = starts;
let mut skip: u64 = (*rem).wrapping_sub(1);
while skip > 0 {
s = s & s.wrapping_sub(1);
skip = skip.wrapping_sub(1);
}
let tok_off: u64 = s.trailing_zeros() as u64;
let tok_lo: u64 = (*cur).wrapping_add(tok_off);
let rw: u64 = ws_m.wrapping_shr(tok_off as u32);
let tok_hi: u64 = if rw == 0 {
find_awk_ws(rec, (*cur).wrapping_add(width))
} else {
tok_lo.wrapping_add(rw.trailing_zeros() as u64)
};
return Some((tok_lo, tok_hi));
}
*rem = (*rem).wrapping_sub(cnt);
*cur = if (non_m.wrapping_shr(width.wrapping_sub(1) as u32) & 1) != 0 {
find_awk_ws(rec, (*cur).wrapping_add(width))
} else {
(*cur).wrapping_add(width)
};
None
}

/// Returns the 0-based `(lo, hi)` span of the 1-based `k`-th field under default whitespace
/// splitting without pushing intermediate spans into `RecordState.fields`, or `(0, 0)` if absent.
pub fn find_nth_field_ws(rec: &[u8], k: u64) -> (u64, u64) {
let n: u64 = rec.len() as u64;
if k == 0 || n == 0 {
return (0, 0);
}
let mut cur: u64 = 0;
let mut rem: u64 = k;
while cur <= n && n.wrapping_sub(cur) >= 64 {
let ws_m: u64 = rt::bytes::mask64_3(rec, cur, b' ', b'\t', b'\n');
if ws_m == 0xffff_ffff_ffff_ffff {
cur = cur.wrapping_add(64);
continue;
}
if let Some(sp) = ws_mask_step_nth(rec, ws_m, 0xffff_ffff_ffff_ffff, 64, &mut cur, &mut rem) {
return sp;
}
}
if cur <= n && n.wrapping_sub(cur) >= 32 {
let v: U8x32 = U8x32::load(rec, cur as usize);
let ws_m: u64 = (v.eq(U8x32::splat(b' ')) | v.eq(U8x32::splat(b'\t')) | v.eq(U8x32::splat(b'\n'))).bitmask() as u64;
if let Some(sp) = ws_mask_step_nth(rec, ws_m, 0xffff_ffff, 32, &mut cur, &mut rem) {
return sp;
}
}
if cur <= n && n.wrapping_sub(cur) >= 16 {
let v: U8x16 = U8x16::load(rec, cur as usize);
let ws_m: u64 = (v.eq(U8x16::splat(b' ')) | v.eq(U8x16::splat(b'\t')) | v.eq(U8x16::splat(b'\n'))).bitmask() as u64;
if let Some(sp) = ws_mask_step_nth(rec, ws_m, 0xffff, 16, &mut cur, &mut rem) {
return sp;
}
}
loop {
let tok_lo: u64 = skip_awk_ws(rec, cur);
if tok_lo >= n {
return (0, 0);
}
let tok_hi: u64 = find_awk_ws(rec, tok_lo.wrapping_add(1));
if rem == 1 {
return (tok_lo, tok_hi);
}
rem = rem.wrapping_sub(1);
cur = tok_hi;
}
}

/// Returns the 0-based `(lo, hi)` span of the 1-based `k`-th field under single-byte `sep`
/// without pushing intermediate spans into `RecordState.fields`, or `(0, 0)` if absent/empty.
pub fn find_nth_field_byte(rec: &[u8], sep: u8, k: u64) -> (u64, u64) {
let n: u64 = rec.len() as u64;
if k == 0 || n == 0 {
return (0, 0);
}
let mut cur: u64 = 0;
let mut scan_from: u64 = 0;
let mut rem: u64 = k;
while scan_from <= n && n.wrapping_sub(scan_from) >= 64 {
let mask: u64 = rec_mask64(rec, scan_from, sep);
if mask != 0 {
if let Some(sp) = drain_nth_mask(mask, scan_from, &mut cur, &mut rem) {
return sp;
}
}
scan_from = scan_from.wrapping_add(64);
}
if n >= 32 && scan_from < n {
if n.wrapping_sub(scan_from) >= 32 {
let mask: u64 = rec_mask32(rec, scan_from, sep);
if mask != 0 {
if let Some(sp) = drain_nth_mask(mask, scan_from, &mut cur, &mut rem) {
return sp;
}
}
scan_from = scan_from.wrapping_add(32);
}
if scan_from < n {
let mask: u64 = rec_tail_mask32(rec, scan_from, n, sep);
if mask != 0 {
if let Some(sp) = drain_nth_mask(mask, scan_from, &mut cur, &mut rem) {
return sp;
}
}
scan_from = n;
}
}
let mut i: u64 = scan_from;
while i < n {
if rec[i as usize] == sep {
if rem == 1 {
return (cur, i);
}
rem = rem.wrapping_sub(1);
cur = i.wrapping_add(1);
}
i = i.wrapping_add(1);
}
if rem == 1 {
(cur, n)
} else {
(0, 0)
}
}

impl RecordState {
/// Ensures field `idx` (`1..=NF`, or `std.u32.MAX` to split all fields) has been lazily split
/// under `rec.saved_fs`.
#[inline(always)]
pub fn ensure_field(&mut self, idx: u32, reader_buf: &[u8], re_cache: &mut RegexCache, enc: Encoding) {
let want: u64 = idx as u64;
if self.split_done || self.fields.len() as u64 >= want {
return;
}
if !self.is_owned {
if self.borrow_lo == self.borrow_hi {
self.split_done = true;
return;
}
match self.saved_fs {
FsSnap::DefaultSpace => {
split_default_space(&reader_buf[self.borrow_lo as usize..self.borrow_hi as usize], want, &mut self.fields, &mut self.split_cursor, &mut self.split_done);
return;
},
FsSnap::SingleByte(sep) => {
split_single_byte(&reader_buf[self.borrow_lo as usize..self.borrow_hi as usize], sep, want, &mut self.fields, &mut self.split_cursor, &mut self.split_done);
return;
},
_ => {},
}
}
ensure_field_slow(self, want, reader_buf, re_cache, enc);
}
}

pub(crate) fn estimate_rebuild_cap(old_len: u64, nf: u64, ofs_len: u64) -> u64 {
let sep_count: u64 = if nf > 1 {
nf - 1
} else {
0
};
if old_len >= MAX_REBUILD_RESERVE {
return MAX_REBUILD_RESERVE;
}
if ofs_len == 0 || sep_count == 0 {
return old_len;
}
let room: u64 = MAX_REBUILD_RESERVE - old_len;
if sep_count >= room / ofs_len {
return MAX_REBUILD_RESERVE;
}
old_len + sep_count * ofs_len
}

impl RecordState {
/// Rebuilds `$0` from `rec.fields` using `ofs`, `convfmt`, and `enc` if `rec.rec0_dirty`,
/// clearing `rec.rec0_strnum` (a rebuilt `$0` is a plain `Str`, never a `Strnum`).
/// Finishes lazy splitting automatically for non-regex `saved_fs`; for `Regex`/`ParagraphRegex`,
/// the caller must call `rec.ensure_field(std.u32.MAX, ...)` before `ensure_rec0` or `pin_slot`.
pub fn ensure_rec0(&mut self, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], reader_buf: &[u8], ofs: &[u8], convfmt: &[u8], enc: Encoding) {
if !self.rec0_dirty {
return;
}
let source_owned: bool = self.is_owned;
let reused: Bytes = if !source_owned && (self.owned_rec.capacity() as u64) <= MAX_REBUILD_RESERVE {
std::mem::replace(rt::own_mut(&mut self.owned_rec), Bytes::new())
} else {
Bytes::new()
};
let old_owned: Bytes = if source_owned {
std::mem::replace(rt::own_mut(&mut self.owned_rec), Bytes::new())
} else {
Bytes::new()
};
let old_rec = if source_owned {
&old_owned[..]
} else {
&reader_buf[self.borrow_lo as usize..self.borrow_hi as usize]
};
if !self.split_done {
if !{ let saved_fs = self.saved_fs; split_non_regex_into(old_rec, saved_fs, enc, u64::MAX, &mut self.fields, &mut self.split_cursor, &mut self.split_done) } {
if self.split_cursor <= old_rec.len() as u64 {
self.fields.push(FieldRef::span(self.split_cursor, old_rec.len() as u64));
}
self.split_cursor = old_rec.len() as u64;
self.split_done = true;
}
}
let nf: u64 = self.fields.len() as u64;
let need_cap: u64 = estimate_rebuild_cap(old_rec.len() as u64, nf, ofs.len() as u64);
let mut out: Bytes = if !source_owned {
let mut b: Bytes = reused;
b.clear();
if (b.capacity() as u64) < need_cap {
bytes_reserve(&mut b, need_cap);
}
b
} else {
Bytes::with_capacity(need_cap as usize)
};
for i in 0..nf {
if i > 0 && !ofs.is_empty() {
rt::push_bytes(&mut out, ofs);
}
let fld_lo: u64 = out.len() as u64;
let fref: FieldRef = self.fields[i as usize];
if fref.is_modified() {
let midx: u64 = fref.mod_idx() as u64;
if midx < self.mod_fields.len() as u64 {
write_val_str_into(self.mod_fields[midx as usize], pool, consts, spans, &mut out, convfmt, enc);
}
} else {
let lo: u64 = fref.lo;
let hi: u64 = fref.hi();
if lo <= hi && hi <= old_rec.len() as u64 {
rt::push_bytes(&mut out, &old_rec[lo as usize..hi as usize]);
}
let fld_hi: u64 = out.len() as u64;
self.fields[i as usize] = FieldRef::span(fld_lo, fld_hi);
}
}
let new_len: u64 = out.len() as u64;
let _ = std::mem::replace(rt::own_mut(&mut self.owned_rec), out);
self.is_owned = true;
self.borrow_lo = 0;
self.borrow_hi = 0;
self.split_cursor = new_len;
self.split_done = true;
self.rec0_dirty = false;
self.rec0_strnum = false;
self.rec0_val = None;
self.last_hash_val = 0;
}
}

/// Record-aware slot pin: if `slot` holds `ValTag.RecSpan`, verifies `slot.rec_gen() == rec.gen`,
/// materializes its bytes into `pool` (preserving `Str` vs `Strnum` provenance), replaces `slot`,
/// and returns `true`. Returns `false` untouched for any non-`RecSpan` slot.
pub fn pin_slot(pool: &mut StrPool, rec: &mut RecordState, reader_buf: &[u8], consts: &[u8], spans: &[ByteSpan], ofs: &[u8], convfmt: &[u8], enc: Encoding, slot: &mut Val) -> Result<bool, RuntimeError> {
if !slot.is_rec_span() {
return Ok(false);
}
if slot.rec_gen() != rec.gen_ {
return Err(RuntimeError { msg: Str::lit("stale record span generation"), safe: false });
}
let field_idx: u32 = slot.id;
if field_idx == 0 {
if rec.rec0_dirty {
rec.ensure_rec0(pool, consts, spans, reader_buf, ofs, convfmt, enc);
}
if let Some(rv) = rec.rec0_val {
*slot = rv;
return Ok(true);
}
let is_sn: bool = rec.rec0_strnum;
let mat: Val = if rec.is_owned {
materialize_bytes(pool, &*rec.owned_rec, is_sn)?
} else {
if rec.borrow_hi < rec.borrow_lo || rec.borrow_hi > reader_buf.len() as u64 {
return Err(RuntimeError { msg: Str::lit("record span out of reader buffer bounds"), safe: false });
}
materialize_bytes(pool, &reader_buf[rec.borrow_lo as usize..rec.borrow_hi as usize], is_sn)?
};
*slot = mat;
return Ok(true);
}
let fidx: u64 = (field_idx - 1) as u64;
if fidx >= rec.fields.len() as u64 {
*slot = Val::str_val(STR_EMPTY);
return Ok(true);
}
let fref: FieldRef = rec.fields[fidx as usize];
if fref.is_modified() {
let midx: u64 = fref.mod_idx() as u64;
if midx >= rec.mod_fields.len() as u64 {
return Err(RuntimeError { msg: Str::lit("modified field index out of bounds"), safe: false });
}
let copied: Val = copy_slot(pool, rec.mod_fields[midx as usize]);
if copied.is_rec_span() {
return Err(RuntimeError { msg: Str::lit("modified field holds unpinned record span"), safe: false });
}
*slot = copied;
} else {
let lo: u64 = fref.lo;
let hi: u64 = fref.hi();
let mat: Val = if rec.is_owned {
if lo > hi || hi > rec.owned_rec.len() as u64 {
return Err(RuntimeError { msg: Str::lit("record field span out of bounds"), safe: false });
}
materialize_bytes(pool, &rec.owned_rec[lo as usize..hi as usize], true)?
} else {
if rec.borrow_hi < rec.borrow_lo || rec.borrow_hi > reader_buf.len() as u64 {
return Err(RuntimeError { msg: Str::lit("record span out of reader buffer bounds"), safe: false });
}
let rec_len: u64 = rec.borrow_hi - rec.borrow_lo;
if lo > hi || hi > rec_len {
return Err(RuntimeError { msg: Str::lit("record field span out of bounds"), safe: false });
}
materialize_bytes(pool, &reader_buf[(rec.borrow_lo + lo) as usize..(rec.borrow_lo + hi) as usize], true)?
};
*slot = mat;
}
Ok(true)
}
